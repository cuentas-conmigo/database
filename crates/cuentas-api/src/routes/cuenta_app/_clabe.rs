//! `GET /v1/cuenta/clabe` y `PUT /v1/cuenta/clabe`
//!
//! La cuenta bancaria que recibe los cobros CoDi de la tallerista: su CLABE, registrada
//! en Pey (`POST /bank-account`), y el estado de ese registro. La CLABE completa nunca
//! se devuelve: la app solo ve sus últimos 4 dígitos.

use actix_web::{HttpResponse, get, http::StatusCode, put, web};
use sea_orm::{ActiveModelTrait, DatabaseConnection, EntityTrait, Set};

use crate::config::AppState;
use crate::error::{AppError, AppResult, ErrorBody};
use crate::models::dto::{BankAccountDto, SaveBankAccountBody};
use crate::models::entities::tallerista;
use crate::services::Sesion;
use crate::services::clabe::{self, EstadoCuenta};
use crate::services::pey::RegisterBankAccount;

/// What the app sees of the instructor's bank account.
fn dto_de(cuenta: &tallerista::Model) -> BankAccountDto {
	let Some(clabe) = cuenta.clabe.as_deref() else {
		return BankAccountDto {
			has_account: false,
			clabe_last4: None,
			holder_name: None,
			status: None,
			error_message: None,
		};
	};
	BankAccountDto {
		has_account: true,
		clabe_last4: Some(clabe::ultimos_digitos(clabe).to_string()),
		holder_name: cuenta.titular_cuenta.clone(),
		status: cuenta.pey_bank_account_status.clone(),
		error_message: cuenta.pey_bank_account_error.clone(),
	}
}

async fn cargar_cuenta(conn: &DatabaseConnection, tallerista_id: i32) -> Result<tallerista::Model, AppError> {
	tallerista::Entity::find_by_id(tallerista_id)
		.one(conn)
		.await?
		.ok_or_else(|| AppError::not_found("tallerista"))
}

/// Reads the instructor's bank account. While Pey still has it `PENDING` or `PROCESSING`,
/// asks Pey for the current status first, so the app stops showing "en revisión" as soon
/// as Banxico activates it (up to 5 business days). A Pey outage does not break the read.
#[utoipa::path(
	tag = "cuenta",
	operation_id = "cuenta_clabe_ver",
	responses(
		(status = 200, description = "The bank account, or `hasAccount: false` when none is saved", body = BankAccountDto),
		(status = 401, description = "Wrong or missing login", body = ErrorBody),
		(status = 404, description = "Tallerista not found", body = ErrorBody),
	),
	security(("basic" = [])),
)]
#[get("/clabe")]
pub(super) async fn ver_clabe(
	conn: web::Data<DatabaseConnection>,
	state: web::Data<AppState>,
	sesion: web::ReqData<Sesion>,
) -> AppResult<HttpResponse> {
	let cuenta = cargar_cuenta(&conn, sesion.id).await?;
	let refrescar = state.payments.pey.is_live()
		&& cuenta.pey_bank_account_id.is_some()
		&& matches!(
			cuenta
				.pey_bank_account_status
				.as_deref()
				.and_then(EstadoCuenta::desde_pey),
			Some(EstadoCuenta::Pendiente | EstadoCuenta::EnProceso)
		);
	if !refrescar {
		return Ok(HttpResponse::Ok().json(dto_de(&cuenta)));
	}
	let id = cuenta.pey_bank_account_id.clone().unwrap_or_default();
	match state.payments.pey.get_bank_account(&id).await {
		Ok(fresca) if fresca.status != cuenta.pey_bank_account_status.clone().unwrap_or_default() => {
			let mut activa: tallerista::ActiveModel = cuenta.into();
			activa.pey_bank_account_status = Set(Some(fresca.status.clone()));
			activa.pey_bank_account_error = Set(fresca.error_message.clone());
			let actualizada = activa.update(conn.get_ref()).await?;
			Ok(HttpResponse::Ok().json(dto_de(&actualizada)))
		}
		Ok(_) => Ok(HttpResponse::Ok().json(dto_de(&cuenta))),
		Err(error) => {
			tracing::warn!(%error, "could not refresh the bank account status");
			Ok(HttpResponse::Ok().json(dto_de(&cuenta)))
		}
	}
}

/// Saves the instructor's CLABE and registers it with Pey. Pey is asked first: if Pey
/// refuses the account, nothing is saved and the instructor can fix the data and retry.
/// A new CLABE replaces the previous one; the old account stays registered at Pey
/// (Pey documents no way to delete one), it simply stops receiving charges.
#[utoipa::path(
	tag = "cuenta",
	operation_id = "cuenta_clabe_guardar",
	request_body = SaveBankAccountBody,
	responses(
		(status = 200, description = "The bank account with its status in Pey", body = BankAccountDto),
		(status = 400, description = "A field to fix, in plain Spanish in `message`", body = ErrorBody),
		(status = 401, description = "Wrong or missing login", body = ErrorBody),
		(status = 404, description = "Tallerista not found", body = ErrorBody),
		(status = 502, description = "Pey could not register the bank account", body = ErrorBody),
	),
	security(("basic" = [])),
)]
#[put("/clabe")]
pub(super) async fn guardar_clabe(
	conn: web::Data<DatabaseConnection>,
	state: web::Data<AppState>,
	sesion: web::ReqData<Sesion>,
	body: web::Json<SaveBankAccountBody>,
) -> AppResult<HttpResponse> {
	let body = body.into_inner();
	let clabe = clabe::validar_clabe(&body.clabe).map_err(AppError::bad_request)?;
	let titular = body.holder_name.trim();
	if titular.is_empty() || titular.chars().count() > 80 {
		return Err(AppError::bad_request("escribe el nombre del titular de la cuenta"));
	}
	let alias = body
		.alias
		.as_deref()
		.map(str::trim)
		.filter(|valor| !valor.is_empty())
		.map(str::to_string);
	let registrada = state
		.payments
		.pey
		.register_bank_account(&RegisterBankAccount {
			clabe: clabe.clone(),
			name: titular.to_string(),
			alias,
			entity: None,
			tax_id: None,
		})
		.await
		.map_err(|error| {
			tracing::warn!(%error, "pey rejected the bank account");
			AppError::new(
				StatusCode::BAD_GATEWAY,
				"pey-unavailable",
				"Pey could not register the bank account",
			)
		})?;
	let cuenta = cargar_cuenta(&conn, sesion.id).await?;
	let mut activa: tallerista::ActiveModel = cuenta.into();
	activa.clabe = Set(Some(clabe));
	activa.titular_cuenta = Set(Some(titular.to_string()));
	activa.pey_bank_account_id = Set(Some(registrada.id));
	activa.pey_bank_account_status = Set(Some(registrada.status));
	activa.pey_bank_account_error = Set(registrada.error_message);
	let actualizada = activa.update(conn.get_ref()).await?;
	Ok(HttpResponse::Ok().json(dto_de(&actualizada)))
}
