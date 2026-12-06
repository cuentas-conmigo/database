//! `/v1/cuenta` — the instructor's own account from the app: sign up and delete it,
//! plus the bank account their CoDi charges go to.

mod _borrar;
mod _clabe;
mod _crear;

use actix_web::web;

use _borrar::borrar_cuenta;
use _clabe::{guardar_clabe, ver_clabe};
use _crear::crear_cuenta;

/// Registra `/cuenta` y sus acciones.
pub fn config(cfg: &mut web::ServiceConfig) {
	cfg.service(
		web::scope("/cuenta")
			.service(crear_cuenta)
			.service(borrar_cuenta)
			.service(ver_clabe)
			.service(guardar_clabe),
	);
}

/// OpenAPI del recurso.
#[derive(utoipa::OpenApi)]
#[openapi(paths(
	_crear::crear_cuenta,
	_borrar::borrar_cuenta,
	_clabe::ver_clabe,
	_clabe::guardar_clabe
))]
pub struct ApiDoc;
