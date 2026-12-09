//! The server's log lines: JSON fields that CloudWatch Logs Insights can query, and one line per
//! request that names the route, never the values in the path or the query string.

use std::io::Write;
use std::sync::{Arc, Mutex};

use actix_web::middleware::from_fn;
use actix_web::{App, HttpResponse, test, web};
use serde_json::Value;
use tracing_subscriber::fmt::MakeWriter;

use cuentas_api::logs;
use cuentas_api::middleware::request_log::{NO_ROUTE, log_requests};

/// Collects what the logger writes, as the server's stdout would.
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
	fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
		self.0.lock().unwrap().extend_from_slice(bytes);
		Ok(bytes.len())
	}

	fn flush(&mut self) -> std::io::Result<()> {
		Ok(())
	}
}

impl<'writer> MakeWriter<'writer> for Captured {
	type Writer = Captured;

	fn make_writer(&'writer self) -> Self::Writer {
		self.clone()
	}
}

impl Captured {
	/// Each line parsed as JSON, without `timestamp`, whose digits could match anything.
	fn lines(&self) -> Vec<Value> {
		let text = String::from_utf8(self.0.lock().unwrap().clone()).unwrap();
		text
			.lines()
			.map(|line| {
				let mut value: Value = serde_json::from_str(line).unwrap_or_else(|_| panic!("not JSON: {line}"));
				value.as_object_mut().unwrap().remove("timestamp");
				value
			})
			.collect()
	}
}

#[actix_web::test]
async fn each_request_is_one_json_line_with_its_route_and_no_values() {
	let captured = Captured::default();
	let _logger = tracing::subscriber::set_default(logs::json_subscriber(captured.clone()));
	let app = test::init_service(
		App::new()
			.wrap(from_fn(log_requests))
			.service(web::scope("/v1").route("/pagos/{id}", web::get().to(|| async { HttpResponse::Ok().finish() }))),
	)
	.await;

	test::call_service(
		&app,
		test::TestRequest::get()
			.uri("/v1/pagos/98765?codigo=no-debe-salir")
			.to_request(),
	)
	.await;
	test::call_service(&app, test::TestRequest::get().uri("/nada").to_request()).await;

	let lines = captured.lines();
	assert_eq!(lines.len(), 2, "{lines:?}");
	let found = &lines[0];
	assert_eq!(found["level"], "INFO");
	assert_eq!(found["target"], "http");
	assert_eq!(found["message"], "request");
	assert_eq!(found["method"], "GET");
	assert_eq!(found["route"], "/v1/pagos/{id}");
	assert_eq!(found["status"], 200);
	assert!(found["elapsed_ms"].is_u64(), "{found}");
	let written = found.to_string();
	assert!(
		!written.contains("98765") && !written.contains("no-debe-salir"),
		"{written}"
	);
	assert_eq!(lines[1]["route"], NO_ROUTE);
	assert_eq!(lines[1]["status"], 404);
}
