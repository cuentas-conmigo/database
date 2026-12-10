//! `/v1/talleres/{id}`: el taller, sus alumnos, lo que se puede cobrar y las solicitudes.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::models::dto::alumnos::StudentDto;
use crate::services::cobros::ChargeOption;

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkshopDto {
	pub id: String,
	pub name: String,
	pub instructor: String,
	pub schedule: String,
	pub monthly_fee: i32,
	/// Annual inscription in MXN; 0 means the workshop charges none.
	pub enrollment_fee: i32,
	pub capacity: u32,
}

/// The workshop's two fees, as the instructor sets them in the app.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkshopFeesBody {
	/// Monthly fee in MXN, 1 to 100000.
	pub monthly_fee: i32,
	/// Annual inscription in MXN, 0 to 100000; 0 means none.
	pub enrollment_fee: i32,
}

#[derive(Serialize, ToSchema)]
pub struct RosterEntryDto {
	pub student: StudentDto,
	/// `paid` or `pending`, for the current month's fee.
	#[schema(value_type = String, example = "pending")]
	pub status: &'static str,
}

#[derive(Serialize, ToSchema)]
pub struct ReviewEntryDto {
	pub student: StudentDto,
	/// `pending` or `waitlist`.
	pub status: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ChargeOptionDto {
	pub id: String,
	pub label: String,
	pub detail: String,
	pub amount: i32,
	/// Whether the student named in `alumno` already paid it; always `false` without `alumno`.
	pub paid: bool,
}

impl ChargeOptionDto {
	pub fn new(option: ChargeOption, paid: bool) -> Self {
		Self {
			id: option.id,
			label: option.label,
			detail: option.detail,
			amount: option.amount,
			paid,
		}
	}
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NewStudentBody {
	pub name: String,
	/// WhatsApp, 10 digits.
	pub phone: String,
	/// Whoever helps them pay, 10 digits.
	#[serde(default)]
	pub helper_phone: Option<String>,
	/// Kept only when `photo_consent` is true.
	#[serde(default)]
	pub photo_uri: Option<String>,
	#[serde(default)]
	pub photo_consent: bool,
}

#[derive(Serialize, ToSchema)]
pub struct CodeDto {
	pub code: String,
}
