//! Pey CoDi client: a simulated one for demos and a live one for real charges.
//! API reference: <https://docs.pey.mx>.

mod live;
mod simulated;
pub mod webhook;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Serialize;

pub use live::{LivePey, PeyCredentials};
pub use simulated::SimulatedPey;

/// What the backend asks Pey for one charge.
#[derive(Clone, Debug)]
pub struct ChargeRequest {
	pub payment_id: String,
	/// Amount in MXN.
	pub amount: f64,
	pub concept: String,
	/// Up to 7 digits; we use the folio number.
	pub num_ref: String,
	pub created_at: DateTime<Utc>,
	/// Pey bank account that receives this CoDi payment. `None` means the account linked
	/// to the API key; the backend always sets it when the tallerista has an ACTIVE account.
	pub bank_account_id: Option<String>,
}

/// A bank account registered with Pey to receive CoDi payments
/// (ver <https://docs.pey.mx/docs/types/bank-account/>).
#[derive(Clone, Debug)]
pub struct BankAccount {
	/// Pey's id; pass it as `bankAccountId` when creating a CoDi QR or push.
	pub id: String,
	/// `PENDING`, `PROCESSING`, `ACTIVE` or `ERROR`. Only `ACTIVE` receives payments.
	pub status: String,
	/// Why the registration failed, when `status` is `ERROR`.
	pub error_message: Option<String>,
}

/// Who owns a bank account, as Pey's `entity` field names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HolderKind {
	Person,
	Business,
}

/// What the backend sends to register a bank account with Pey (`POST /bank-account`,
/// <https://docs.pey.mx/en/docs/api/register-bank-account/>). Pey requires `alias`, `name`,
/// `clabe` and `entity`; `taxId` is optional.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterBankAccount {
	/// CLABE de 18 dígitos.
	pub clabe: String,
	/// Legal full name of the account holder, as the bank has it.
	pub name: String,
	/// Short name to recognize the account in Pey; never empty.
	pub alias: String,
	pub entity: HolderKind,
	/// RFC of the holder: 13 characters for a person, 12 for a business.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub tax_id: Option<String>,
}

impl RegisterBankAccount {
	/// An instructor's own account. Without an alias, the holder's name stands in for it.
	pub fn personal(clabe: String, name: String, alias: Option<String>) -> Self {
		let alias = alias
			.map(|alias| alias.trim().to_string())
			.filter(|alias| !alias.is_empty())
			.unwrap_or_else(|| name.clone());
		Self {
			clabe,
			name,
			alias,
			entity: HolderKind::Person,
			tax_id: None,
		}
	}
}

/// A CoDi QR created by Pey.
#[derive(Clone, Debug)]
pub struct QrCharge {
	/// Banxico IDC.
	pub qr_id: String,
	/// Payload to draw as a QR.
	pub qr_string: String,
}

/// A CoDi push sent to a phone.
#[derive(Clone, Debug)]
pub struct PushCharge {
	pub transaction_id: String,
}

/// References to look a charge up again at Pey.
#[derive(Clone, Debug, Default)]
pub struct ChargeRefs<'a> {
	pub payment_id: &'a str,
	pub qr_id: Option<&'a str>,
	pub transaction_id: Option<&'a str>,
	pub created_at: Option<DateTime<Utc>>,
}

/// A charge Pey reports as paid.
#[derive(Clone, Debug, PartialEq)]
pub struct Paid {
	pub at: DateTime<Utc>,
	/// Pey's transaction (ULID), when Pey names one.
	pub transaction_id: Option<String>,
}

#[derive(Debug)]
pub struct PeyError(pub String);

impl std::fmt::Display for PeyError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str(&self.0)
	}
}

impl std::error::Error for PeyError {}

#[async_trait]
pub trait PeyClient: Send + Sync {
	/// Whether this client moves real money.
	fn is_live(&self) -> bool;
	async fn create_qr(&self, request: &ChargeRequest) -> Result<QrCharge, PeyError>;
	async fn create_push(&self, request: &ChargeRequest, phone: &str) -> Result<PushCharge, PeyError>;
	/// The payment if Pey (or the simulation) says the charge was paid; `None` while pending.
	async fn paid(&self, refs: &ChargeRefs<'_>) -> Result<Option<Paid>, PeyError>;
	/// Secret to verify webhooks; `None` means webhooks cannot be trusted.
	fn webhook_secret(&self) -> Option<&str>;
	/// Registers a CLABE with Pey (`POST /bank-account`); it starts `PENDING` and Pey
	/// activates it with Banxico within 5 business days.
	async fn register_bank_account(&self, account: &RegisterBankAccount) -> Result<BankAccount, PeyError>;
	/// Reads a registered bank account and its CoDi status (`GET /bank-account/:id`).
	async fn get_bank_account(&self, id: &str) -> Result<BankAccount, PeyError>;
}

/// Keeps a CoDi concept short; Pey does not document a maximum.
pub fn short_concept(concept: &str) -> String {
	concept.chars().take(40).collect()
}
