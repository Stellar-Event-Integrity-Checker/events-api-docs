//! Checks on user input, run before any work is done.
//!
//! Each check returns `Ok(())` or a 400 `VALIDATION_ERROR` whose message
//! names the field and says what is wrong, so API users can fix it.

use crate::error::ApiError;

/// Length of a Stellar StrKey (contract IDs included).
const STRKEY_LENGTH: usize = 56;

/// A 400 error for an invalid field.
fn invalid(message: String) -> ApiError {
    ApiError::new(
        axum::http::StatusCode::BAD_REQUEST,
        "VALIDATION_ERROR",
        message,
    )
}

/// A contract ID must look like a contract StrKey: 56 characters, starting
/// with `C`, using only the base32 alphabet (A-Z and 2-7).
pub fn validate_contract_id(contract_id: &str) -> Result<(), ApiError> {
    if !contract_id.starts_with('C') {
        return Err(invalid(format!(
            "contract_id must start with 'C', got '{contract_id}'"
        )));
    }
    if contract_id.len() != STRKEY_LENGTH {
        return Err(invalid(format!(
            "contract_id must be {STRKEY_LENGTH} characters, got {}",
            contract_id.len()
        )));
    }
    let is_base32 = |c: char| c.is_ascii_uppercase() || ('2'..='7').contains(&c);
    if !contract_id.chars().all(is_base32) {
        return Err(invalid(
            "contract_id may only contain the letters A-Z and the digits 2-7".to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL_CONTRACT: &str = "CB4AKMZANAGL7VLHPWMEAUC6YYAXJPROMLBHKJNOEAMHUEYRLR2DYKAG";

    #[test]
    fn real_contract_id_is_valid() {
        assert_eq!(validate_contract_id(REAL_CONTRACT), Ok(()));
    }

    #[test]
    fn account_id_is_rejected() {
        let error =
            validate_contract_id("GB4AKMZANAGL7VLHPWMEAUC6YYAXJPROMLBHKJNOEAMHUEYRLR2DYKAG")
                .unwrap_err();
        assert_eq!(error.code, "VALIDATION_ERROR");
        assert!(error.message.contains("must start with 'C'"));
    }

    #[test]
    fn wrong_length_is_rejected() {
        let error = validate_contract_id("CB4AK").unwrap_err();
        assert_eq!(error.message, "contract_id must be 56 characters, got 5");
    }

    #[test]
    fn lowercase_or_bad_digits_are_rejected() {
        let lower = REAL_CONTRACT.to_lowercase().replacen('c', "C", 1);
        assert!(validate_contract_id(&lower).is_err());
        let with_one = REAL_CONTRACT.replacen('B', "1", 1);
        assert!(validate_contract_id(&with_one).is_err());
    }
}
