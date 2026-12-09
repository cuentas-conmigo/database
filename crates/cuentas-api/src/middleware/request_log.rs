//! One log line per request: method, route, status and how long it took. Never the body, the
//! query string or the values in the path, which can carry codes and personal data.

use std::time::Instant;

use actix_web::Error;
use actix_web::body::MessageBody;
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::middleware::Next;

/// Route logged for requests that matched none, such as a CORS preflight or an unknown path.
pub const NO_ROUTE: &str = "(no route)";

/// Logs each request once it is answered, under the `http` target. `route` is the pattern
/// (`/v1/pagos/{id}`), not the path.
pub async fn log_requests(
	req: ServiceRequest,
	next: Next<impl MessageBody>,
) -> Result<ServiceResponse<impl MessageBody>, Error> {
	let method = req.method().clone();
	let started = Instant::now();
	let result = next.call(req).await;
	let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
	let (status, route) = match &result {
		Ok(response) => (response.status(), response.request().match_pattern()),
		Err(error) => (error.as_response_error().status_code(), None),
	};
	tracing::info!(
		target: "http",
		method = %method,
		route = route.as_deref().unwrap_or(NO_ROUTE),
		status = status.as_u16(),
		elapsed_ms,
		"request"
	);
	result
}
