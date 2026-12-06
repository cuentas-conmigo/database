//! The CLABE gate: with Pey live, a CoDi charge needs an ACTIVE bank account, and when
//! there is one its `bankAccountId` travels in the charge Pey receives.

use std::sync::{Arc, Mutex};

use actix_web::{App, HttpResponse, HttpServer, web};
use sea_orm::{ConnectionTrait, DbBackend, Statement};
use serde_json::{Value, json};

use cuentas_api::services;
use cuentas_api::services::cobros::{Method, NewPayment, PaymentError, PaymentService};
use cuentas_api::services::eventos::MemoryEvents;
use cuentas_api::services::pey::{LivePey, PeyCredentials};

#[derive(Default)]
struct Seen {
	qr_body: Option<Value>,
}

async fn fake_pey(seen: Arc<Mutex<Seen>>) -> String {
	let server = HttpServer::new(move || {
		let seen = seen.clone();
		App::new().app_data(web::Data::new(seen)).route(
			"/codi/qr",
			web::post().to(|body: web::Json<Value>, seen: web::Data<Arc<Mutex<Seen>>>| async move {
				let mut seen = seen.lock().unwrap();
				seen.qr_body = Some(body.into_inner());
				HttpResponse::Ok().json(json!({ "id": "35a13c183a", "qrString": "00020101021226850014MX.ORG.CODI" }))
			}),
		)
	})
	.workers(1)
	.bind(("127.0.0.1", 0))
	.unwrap();
	let address = server.addrs()[0];
	actix_web::rt::spawn(server.run());
	format!("http://{address}")
}

async fn tallerista_demo(conn: &sea_orm::DatabaseConnection) -> (i32, i32, i32) {
	let siembra = services::Siembra {
		datos: true,
		admin_clave: None,
		demo: Some(("mariagonzalez".into(), "clave-de-prueba".into())),
	};
	services::sembrar(conn, &siembra).await.unwrap();
	let ids = conn
		.query_one_raw(Statement::from_string(
			DbBackend::Postgres,
			"SELECT t.id AS tallerista, w.id AS taller, a.id AS alumno
             FROM talleristas t JOIN talleres w ON w.tallerista_id = t.id
             JOIN inscripciones_taller i ON i.taller_id = w.id JOIN alumnos a ON a.id = i.alumno_id
             WHERE t.usuario = 'mariagonzalez' AND a.nombre = 'Rosa Martínez'",
		))
		.await
		.unwrap()
		.unwrap();
	(
		ids.try_get("", "tallerista").unwrap(),
		ids.try_get("", "taller").unwrap(),
		ids.try_get("", "alumno").unwrap(),
	)
}

fn servicio(base_url: String) -> PaymentService {
	let credentials =
		PeyCredentials::parse(r#"{"apiKey":"test-key","webhookSecret":"whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw"}"#).unwrap();
	PaymentService {
		pey: Arc::new(LivePey::new(base_url, credentials).unwrap()),
		events: Arc::new(MemoryEvents::default()),
		period: "2026-12".into(),
		amount_override: Some(1.0),
		approval_required: true,
	}
}

#[actix_web::test]
async fn sin_cuenta_activa_el_cobro_codi_no_se_crea() {
	let conn = services::base_de_prueba().await;
	let (tallerista, taller, alumno) = tallerista_demo(&conn).await;
	// The demo account is approved by the seed, but it has no CLABE at all.
	let service = servicio(fake_pey(Arc::new(Mutex::new(Seen::default()))).await);

	let resultado = service
		.start(
			&conn,
			NewPayment {
				tallerista_id: tallerista,
				workshop_id: taller,
				student_id: alumno,
				option_id: "monthly-2026-12".into(),
				method: Method::Qr,
				amount: 130.0,
			},
		)
		.await;

	assert!(matches!(resultado, Err(PaymentError::NoBankAccount)));
	// Cash never needs a bank account.
	let efectivo = service
		.start(
			&conn,
			NewPayment {
				tallerista_id: tallerista,
				workshop_id: taller,
				student_id: alumno,
				option_id: "monthly-2026-12".into(),
				method: Method::Cash,
				amount: 130.0,
			},
		)
		.await
		.unwrap();
	assert!(efectivo.is_paid());
}

#[actix_web::test]
async fn con_cuenta_activa_el_cobro_lleva_su_bank_account_id() {
	let seen = Arc::new(Mutex::new(Seen::default()));
	let conn = services::base_de_prueba().await;
	let (tallerista, taller, alumno) = tallerista_demo(&conn).await;
	conn
		.execute_raw(Statement::from_sql_and_values(
			DbBackend::Postgres,
			"UPDATE talleristas SET clabe = $1, pey_bank_account_id = $2, pey_bank_account_status = 'ACTIVE' WHERE id = $3",
			[
				"012180015826225713".into(),
				"01testbankaccount".into(),
				tallerista.into(),
			],
		))
		.await
		.unwrap();
	let service = servicio(fake_pey(seen.clone()).await);

	let payment = service
		.start(
			&conn,
			NewPayment {
				tallerista_id: tallerista,
				workshop_id: taller,
				student_id: alumno,
				option_id: "monthly-2026-12".into(),
				method: Method::Qr,
				amount: 130.0,
			},
		)
		.await
		.unwrap();

	assert!(!payment.is_paid());
	let body = seen.lock().unwrap().qr_body.clone().unwrap();
	assert_eq!(body["bankAccountId"], "01testbankaccount");
	assert_eq!(body["amount"], 1.0);
}
