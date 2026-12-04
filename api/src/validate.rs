//! Checks on user input, run before any work is done.
//!
//! Each check returns `Ok(())` or a 400 `VALIDATION_ERROR` whose message
//! names the field and says what is wrong, so API users can fix it.

use url::Url;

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

/// Largest number of ledgers one request may check. Each ledger means
/// fetching and decoding all of its transactions, so this bounds the work
/// (and the RPC traffic) a single request can cause.
pub const MAX_LEDGER_RANGE: u32 = 5000;

/// The range `from_ledger..=to_ledger` must be valid and at most
/// [`MAX_LEDGER_RANGE`] ledgers long.
pub fn validate_range(from_ledger: u32, to_ledger: u32) -> Result<(), ApiError> {
    if from_ledger == 0 {
        return Err(invalid("from_ledger must be at least 1".to_string()));
    }
    if from_ledger > to_ledger {
        return Err(invalid(format!(
            "from_ledger ({from_ledger}) must not be greater than to_ledger ({to_ledger})"
        )));
    }
    let ledger_count = to_ledger - from_ledger + 1;
    if ledger_count > MAX_LEDGER_RANGE {
        return Err(invalid(format!(
            "the range covers {ledger_count} ledgers; the maximum is {MAX_LEDGER_RANGE}"
        )));
    }
    Ok(())
}

/// The RPC URL must parse, use `https` (unless `require_https` is false,
/// which only tests do, to talk to a local fake server) and point at a host
/// on the allowlist.
///
/// Allowlist entries are host names, optionally with a port
/// (`soroban-testnet.stellar.org`, `127.0.0.1:8000`). Without an allowlist
/// anyone could make this service send requests to any server, including
/// internal ones (server-side request forgery).
pub fn validate_rpc_url(
    rpc_url: &str,
    allowlist: &[String],
    require_https: bool,
) -> Result<(), ApiError> {
    let url = Url::parse(rpc_url)
        .map_err(|_| invalid(format!("rpc_url is not a valid URL: '{rpc_url}'")))?;
    if require_https && url.scheme() != "https" {
        return Err(invalid(format!(
            "rpc_url must use https, got '{}'",
            url.scheme()
        )));
    }
    let host = url.host_str().unwrap_or_default();
    let host_and_port = match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    };
    if !allowlist
        .iter()
        .any(|allowed| allowed.eq_ignore_ascii_case(&host_and_port))
    {
        return Err(invalid(format!(
            "rpc_url host '{host_and_port}' is not on this server's allowlist"
        )));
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

    #[test]
    fn ranges_up_to_the_limit_are_valid() {
        assert_eq!(validate_range(100, 100), Ok(()));
        assert_eq!(validate_range(1, MAX_LEDGER_RANGE), Ok(()));
    }

    #[test]
    fn too_long_range_is_rejected() {
        let error = validate_range(1, MAX_LEDGER_RANGE + 1).unwrap_err();
        assert_eq!(
            error.message,
            "the range covers 5001 ledgers; the maximum is 5000"
        );
    }

    #[test]
    fn backwards_or_zero_range_is_rejected() {
        assert!(validate_range(200, 100)
            .unwrap_err()
            .message
            .contains("must not be greater"));
        assert!(validate_range(0, 100).is_err());
    }

    fn allowlist() -> Vec<String> {
        vec![
            "soroban-testnet.stellar.org".to_string(),
            "127.0.0.1:8000".to_string(),
        ]
    }

    #[test]
    fn allowlisted_https_url_is_valid() {
        assert_eq!(
            validate_rpc_url("https://soroban-testnet.stellar.org", &allowlist(), true),
            Ok(())
        );
        assert_eq!(
            validate_rpc_url("https://SOROBAN-TESTNET.stellar.org/", &allowlist(), true),
            Ok(())
        );
    }

    #[test]
    fn plain_http_is_rejected() {
        let error =
            validate_rpc_url("http://soroban-testnet.stellar.org", &allowlist(), true).unwrap_err();
        assert_eq!(error.message, "rpc_url must use https, got 'http'");
    }

    #[test]
    fn host_not_on_allowlist_is_rejected() {
        let error = validate_rpc_url("https://evil.example.com", &allowlist(), true).unwrap_err();
        assert!(error
            .message
            .contains("'evil.example.com' is not on this server's allowlist"));
        // Same host but a port that is not allowed.
        assert!(validate_rpc_url(
            "https://soroban-testnet.stellar.org:8443",
            &allowlist(),
            true
        )
        .is_err());
    }

    #[test]
    fn garbage_url_is_rejected() {
        assert!(validate_rpc_url("not a url", &allowlist(), true)
            .unwrap_err()
            .message
            .contains("not a valid URL"));
    }

    #[test]
    fn http_is_allowed_only_when_https_is_not_required() {
        assert_eq!(
            validate_rpc_url("http://127.0.0.1:8000", &allowlist(), false),
            Ok(())
        );
        assert!(validate_rpc_url("http://127.0.0.1:8000", &allowlist(), true).is_err());
    }
}
