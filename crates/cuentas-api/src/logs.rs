//! How the API writes its logs: coloured text on a laptop, and one JSON object per line on the
//! server (`LOG_FORMAT=json`), which CloudWatch Logs Insights reads field by field.

use tracing::Subscriber;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::util::SubscriberInitExt;

/// Levels when `RUST_LOG` is not set: the API's own events, without a line per database query.
const DEFAULT_FILTER: &str = "info,sqlx=warn";

fn filter() -> EnvFilter {
	EnvFilter::try_from_default_env().unwrap_or_else(|_| DEFAULT_FILTER.into())
}

/// JSON lines with each event's fields at the top level: `timestamp`, `level`, `target`,
/// `message`, and fields such as `pago_id` or `error`.
pub fn json_subscriber<W>(writer: W) -> impl Subscriber + Send + Sync + 'static
where
	W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
{
	tracing_subscriber::fmt()
		.json()
		.flatten_event(true)
		.with_current_span(false)
		.with_span_list(false)
		.with_env_filter(filter())
		.with_writer(writer)
		.finish()
}

/// Installs the global logger: JSON with `LOG_FORMAT=json`, coloured text otherwise.
pub fn init() {
	if std::env::var("LOG_FORMAT").is_ok_and(|format| format.eq_ignore_ascii_case("json")) {
		json_subscriber(std::io::stdout).init();
	} else {
		tracing_subscriber::fmt().with_env_filter(filter()).init();
	}
}
