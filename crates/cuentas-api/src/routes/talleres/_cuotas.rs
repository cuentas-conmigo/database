//! `PUT /v1/talleres/{id}/cuotas`

use actix_web::{HttpResponse, put, web};
use sea_orm::DatabaseConnection;

use super::_ver::workshop_dto;
use crate::config::AppState;
use crate::error::{AppError, AppResult, ErrorBody};
use crate::models::dto::{WorkshopDto, WorkshopFeesBody};
use crate::routes::comun::id;
use crate::services::{Sesion, cambiar_cuotas_taller};

/// Sets the workshop's monthly fee and annual inscription. They apply to charges started from now on.
#[utoipa::path(
	tag = "talleres",
	operation_id = "talleres_cuotas",
	params(("id" = String, Path, description = "Workshop id")),
	request_body = WorkshopFeesBody,
	responses(
		(status = 200, description = "The workshop with its new fees", body = WorkshopDto),
		(status = 400, description = "A fee out of range, in plain Spanish in `message`", body = ErrorBody),
		(status = 401, description = "Wrong or missing login", body = ErrorBody),
		(status = 404, description = "Not a workshop of this tallerista", body = ErrorBody),
	),
	security(("basic" = [])),
)]
#[put("/{id}/cuotas")]
pub(super) async fn cuotas_del_taller(
	conn: web::Data<DatabaseConnection>,
	state: web::Data<AppState>,
	sesion: web::ReqData<Sesion>,
	path: web::Path<String>,
	body: web::Json<WorkshopFeesBody>,
) -> AppResult<HttpResponse> {
	let body = body.into_inner();
	if !(1..=100_000).contains(&body.monthly_fee) {
		return Err(AppError::bad_request("la cuota mensual debe ser de 1 a 100000 pesos"));
	}
	if !(0..=100_000).contains(&body.enrollment_fee) {
		return Err(AppError::bad_request("la inscripción debe ser de 0 a 100000 pesos"));
	}
	let row = state
		.payments
		.workshop(&conn, sesion.id, id(&path, "workshop")?)
		.await?;
	let row = cambiar_cuotas_taller(&conn, row, body.monthly_fee, body.enrollment_fee).await?;
	Ok(HttpResponse::Ok().json(workshop_dto(&conn, &state, row).await?))
}
