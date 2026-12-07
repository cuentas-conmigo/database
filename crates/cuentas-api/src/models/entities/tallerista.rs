use sea_orm::entity::prelude::*;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize)]
#[sea_orm(table_name = "talleristas")]
pub struct Model {
	#[sea_orm(primary_key)]
	pub id: i32,
	pub nombre: String,
	pub oficio: String,
	pub pey_api_key_id: String,
	pub usuario: Option<String>,
	pub telefono: Option<String>,
	#[serde(skip_serializing)]
	pub clave_hash: Option<String>,
	/// CLABE de 18 dígitos de la cuenta que recibe los cobros CoDi. Nunca se devuelve
	/// a la app: solo sus últimos 4 dígitos (`GET /v1/cuenta/clabe`).
	#[serde(skip_serializing)]
	pub clabe: Option<String>,
	/// Nombre legal del titular de la cuenta, como está en el banco (puede no ser la
	/// tallerista: en el DIF, la cuenta es del DIF).
	#[serde(skip_serializing)]
	pub titular_cuenta: Option<String>,
	/// Id que Pey dio a la cuenta registrada (`bankAccountId`); es lo que viaja en cada
	/// cobro CoDi. `None` hasta que la cuenta se registra en Pey.
	#[serde(skip_serializing)]
	pub pey_bank_account_id: Option<String>,
	/// Estado en Pey: `PENDING`, `PROCESSING`, `ACTIVE` o `ERROR`. Solo `ACTIVE` recibe pagos.
	#[serde(skip_serializing)]
	pub pey_bank_account_status: Option<String>,
	/// Motivo que dio Pey cuando el registro falló (`codiStatus: ERROR`).
	#[serde(skip_serializing)]
	pub pey_bank_account_error: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
