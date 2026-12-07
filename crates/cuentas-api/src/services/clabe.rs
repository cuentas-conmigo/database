//! La CLABE de la cuenta que recibe los cobros CoDi de cada tallerista.
//!
//! La CLABE vive en `talleristas` (ver `migrations/0006_clabe_tallerista.sql`): una cuenta
//! por tallerista, siempre leída junto con su fila al cobrar, así que una tabla aparte
//! solo añadiría un join. Pey guarda su propio id de la cuenta (`pey_bank_account_id`)
//! y su estado (`PENDING` → `PROCESSING` → `ACTIVE`); solo una cuenta `ACTIVE` recibe
//! pagos. La CLABE completa nunca sale del servidor: la app solo ve sus últimos 4 dígitos.

use sea_orm::{DatabaseConnection, DbErr, EntityTrait};

use crate::models::entities::tallerista;

/// Pesos del dígito verificador de Banxico: 3, 7, 1, repetidos sobre los primeros 17 dígitos.
const PESOS: [u32; 3] = [3, 7, 1];

/// Revisa una CLABE: 18 dígitos y el dígito verificador de Banxico. Devuelve los 18 dígitos
/// limpios (sin espacios ni guiones), o el mensaje en claro para la tallerista.
///
/// El dígito verificador solo caza errores de dedo: una CLABE inventada puede pasarlo
/// (por ejemplo, `000000000000000000` lo pasa). Lo que prueba que la cuenta existe es
/// el registro en Pey con Banxico, no esta revisión.
pub fn validar_clabe(valor: &str) -> Result<String, &'static str> {
	let digitos: String = valor.chars().filter(char::is_ascii_digit).collect();
	if digitos.len() != 18 {
		return Err("la CLABE tiene 18 dígitos");
	}
	if !digito_verificador_valido(&digitos) {
		return Err("revisa la CLABE, un dígito no coincide");
	}
	Ok(digitos)
}

/// El dígito 18 es el verificador de los 17 primeros, con pesos 3-7-1.
pub fn digito_verificador_valido(clabe: &str) -> bool {
	let digitos: Vec<u32> = clabe.chars().filter_map(|caracter| caracter.to_digit(10)).collect();
	if digitos.len() != 18 {
		return false;
	}
	let suma: u32 = digitos[..17]
		.iter()
		.enumerate()
		.map(|(indice, digito)| digito * PESOS[indice % 3])
		.sum();
	(10 - suma % 10) % 10 == digitos[17]
}

/// Últimos 4 dígitos, lo único de la CLABE que la app llega a ver.
pub fn ultimos_digitos(clabe: &str) -> &str {
	clabe.get(clabe.len().saturating_sub(4)..).unwrap_or(clabe)
}

/// Estados de la cuenta en Pey (ver <https://docs.pey.mx/docs/types/bank-account/>).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoCuenta {
	/// Pey recibió la cuenta; todavía no la manda a Banxico.
	Pendiente,
	/// El registro con Banxico está en curso.
	EnProceso,
	/// Registrada: ya puede recibir pagos CoDi.
	Activa,
	/// El registro falló; Pey explica el motivo en `errorMessage`.
	Error,
}

impl EstadoCuenta {
	pub fn desde_pey(valor: &str) -> Option<Self> {
		match valor {
			"PENDING" => Some(Self::Pendiente),
			"PROCESSING" => Some(Self::EnProceso),
			"ACTIVE" => Some(Self::Activa),
			"ERROR" => Some(Self::Error),
			_ => None,
		}
	}

	pub fn como_texto(self) -> &'static str {
		match self {
			Self::Pendiente => "PENDING",
			Self::EnProceso => "PROCESSING",
			Self::Activa => "ACTIVE",
			Self::Error => "ERROR",
		}
	}
}

/// La cuenta Pey activa de la tallerista, lista para recibir un cobro CoDi: su
/// `bankAccountId`. `None` cuando no hay cuenta registrada o todavía no está activa.
pub async fn cuenta_activa_para_cobro(conn: &DatabaseConnection, tallerista_id: i32) -> Result<Option<String>, DbErr> {
	let Some(cuenta) = tallerista::Entity::find_by_id(tallerista_id).one(conn).await? else {
		return Ok(None);
	};
	let activa = cuenta.pey_bank_account_status.as_deref() == Some(EstadoCuenta::Activa.como_texto());
	Ok(if activa { cuenta.pey_bank_account_id } else { None })
}

#[cfg(test)]
mod tests {
	use super::*;

	/// CLABE de la cuenta de pruebas de Pey, publicada en su documentación.
	const CLABE_PEY: &str = "012180015826225713";

	#[test]
	fn acepta_clabes_validas_con_espacios() {
		assert_eq!(validar_clabe("0121 8001 5826 2257 13"), Ok(CLABE_PEY.to_string()));
		assert_eq!(
			validar_clabe("002180000000123452"),
			Ok("002180000000123452".to_string())
		);
	}

	#[test]
	fn rechaza_clabes_cortas_y_con_el_verificador_mal() {
		assert!(validar_clabe("01218001582622571").is_err());
		assert!(validar_clabe("012180015826225714").is_err());
		assert!(validar_clabe("01218001582622571A").is_err());
	}

	#[test]
	fn el_verificador_solo_caza_errores_de_dedo() {
		// El dummy del test de webhook pasa el verificador: por eso el registro en Pey
		// con Banxico —no esta revisión— es lo que prueba que la cuenta existe.
		assert!(digito_verificador_valido("000000000000000000"));
	}

	#[test]
	fn muestra_solo_los_ultimos_cuatro() {
		assert_eq!(ultimos_digitos(CLABE_PEY), "5713");
	}

	#[test]
	fn lee_los_estados_de_pey() {
		assert_eq!(EstadoCuenta::desde_pey("PENDING"), Some(EstadoCuenta::Pendiente));
		assert_eq!(EstadoCuenta::desde_pey("PROCESSING"), Some(EstadoCuenta::EnProceso));
		assert_eq!(EstadoCuenta::desde_pey("ACTIVE"), Some(EstadoCuenta::Activa));
		assert_eq!(EstadoCuenta::desde_pey("ERROR"), Some(EstadoCuenta::Error));
		assert_eq!(EstadoCuenta::desde_pey("OTRO"), None);
		assert_eq!(EstadoCuenta::Activa.como_texto(), "ACTIVE");
	}
}
