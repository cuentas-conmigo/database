//! `/v1/cuenta/clabe`: la cuenta bancaria que recibe los cobros CoDi.
//!
//! La CLABE completa nunca se devuelve: la app solo ve sus últimos 4 dígitos.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// What the app sends to save the instructor's bank account.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SaveBankAccountBody {
	/// CLABE de 18 dígitos.
	pub clabe: String,
	/// Legal full name of the account holder, as the bank has it.
	pub holder_name: String,
	/// Short name to recognize the account; optional.
	#[serde(default)]
	pub alias: Option<String>,
}

/// The instructor's bank account for CoDi charges, as the app sees it.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BankAccountDto {
	/// `false` when no CLABE has been saved yet.
	pub has_account: bool,
	/// Last 4 digits of the CLABE; absent when there is no account.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub clabe_last4: Option<String>,
	/// Legal full name of the account holder; absent when there is no account.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub holder_name: Option<String>,
	/// `PENDING`, `PROCESSING`, `ACTIVE` or `ERROR`; absent when there is no account.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub status: Option<String>,
	/// Why Pey refused the registration, when `status` is `ERROR`.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub error_message: Option<String>,
}
