use actix_web::middleware::from_fn;
use actix_web::{App, HttpServer, web};
use cuentas_api::middleware::{auth, request_log};
use cuentas_api::services::cobros::reconcile_forever;
use cuentas_api::{app, config::Config, logs, routes};

// Durante el desarrollo, Actix recomienda recargar con:
// watchexec -e rs -r cargo run
#[actix_web::main]
async fn main() -> std::io::Result<()> {
	logs::init();
	let config = Config::from_env();
	let shared = app::build(&config)
		.await
		.map_err(|error| std::io::Error::other(error.to_string()))?;
	let db = shared.db;
	let api = web::Data::new(shared.api);
	if let Some(every) = config.pey.reconcile_every {
		let (api, db) = (api.clone(), db.clone());
		actix_web::rt::spawn(async move { reconcile_forever(&api.payments, &db, every).await });
	}

	let direccion = format!("0.0.0.0:{}", config.port);
	println!("Servidor en http://127.0.0.1:{}", config.port);
	println!(
		"También acepta conexiones de otros equipos en el puerto {}",
		config.port
	);

	HttpServer::new(move || {
		App::new()
			.app_data(web::Data::new(db.clone()))
			.app_data(api.clone())
			.wrap(auth::ControlAcceso)
			.wrap(app::cors())
			.wrap(from_fn(request_log::log_requests))
			.configure(routes::config)
	})
	.bind(direccion)?
	.run()
	.await
}
