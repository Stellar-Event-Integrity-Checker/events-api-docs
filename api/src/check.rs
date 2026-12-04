//! `POST /v1/check`: run an events-core audit and return its JSON report.
//!
//! Request body:
//! ```json
//! { "rpc_url": "https://soroban-testnet.stellar.org",
//!   "contract_id": "C...", "from_ledger": 6075156, "to_ledger": 6075255 }
//! ```

use axum::extract::rejection::JsonRejection;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use events_core::report::Report;
use events_core::rpc::{RpcClient, RpcError};
use events_core::CheckError;
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::validate::{validate_contract_id, validate_range, validate_rpc_url};
use crate::AppState;

/// The JSON body of a check request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CheckRequest {
    pub rpc_url: String,
    pub contract_id: String,
    pub from_ledger: u32,
    /// Inclusive.
    pub to_ledger: u32,
}

/// Validate every field; stop at the first problem.
fn validate(request: &CheckRequest, state: &AppState) -> Result<(), ApiError> {
    validate_rpc_url(
        &request.rpc_url,
        &state.config.rpc_allowlist,
        state.require_https,
    )?;
    validate_contract_id(&request.contract_id)?;
    validate_range(request.from_ledger, request.to_ledger)
}

/// Turn an events-core failure into the API error clients see.
///
/// | events-core error | HTTP | code |
/// |---|---|---|
/// | range outside the RPC's history | 422 | `OUT_OF_RETENTION` |
/// | invalid range | 400 | `VALIDATION_ERROR` |
/// | network error, HTTP error from the RPC | 502 | `RPC_UNAVAILABLE` |
/// | JSON-RPC error from the RPC | 502 | `RPC_ERROR` |
/// | unreadable RPC answer or metadata | 502 | `RPC_BAD_RESPONSE` |
pub fn map_check_error(error: CheckError) -> ApiError {
    let message = error.to_string();
    let (status, code) = match &error {
        CheckError::Rpc(RpcError::OutOfRetention { .. } | RpcError::RetentionRejected(_)) => {
            (StatusCode::UNPROCESSABLE_ENTITY, "OUT_OF_RETENTION")
        }
        CheckError::Rpc(RpcError::InvalidRange(_)) => (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
        CheckError::Rpc(RpcError::Network(_) | RpcError::HttpStatus(_)) => {
            (StatusCode::BAD_GATEWAY, "RPC_UNAVAILABLE")
        }
        CheckError::Rpc(RpcError::JsonRpc { .. }) => (StatusCode::BAD_GATEWAY, "RPC_ERROR"),
        CheckError::Rpc(RpcError::InvalidResponse(_)) | CheckError::Meta(_) => {
            (StatusCode::BAD_GATEWAY, "RPC_BAD_RESPONSE")
        }
    };
    ApiError::new(status, code, message)
}

/// Handler for `POST /v1/check`.
///
/// `payload` is a `Result` so that a malformed body becomes our own
/// `{code, message}` error instead of axum's plain-text rejection.
pub async fn check(
    State(state): State<AppState>,
    payload: Result<Json<CheckRequest>, JsonRejection>,
) -> Result<Json<Report>, ApiError> {
    let Json(request) = payload.map_err(|rejection| {
        ApiError::new(
            StatusCode::BAD_REQUEST,
            "INVALID_JSON",
            rejection.body_text(),
        )
    })?;
    validate(&request, &state)?;

    let client = RpcClient::new(&request.rpc_url)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL", e.to_string()))?;
    // Stop the audit if it runs too long; the client gets a 504 instead of
    // waiting forever on a slow RPC.
    let audit = events_core::check(
        &client,
        &request.contract_id,
        request.from_ledger,
        request.to_ledger,
    );
    let report = tokio::time::timeout(state.config.request_timeout, audit)
        .await
        .map_err(|_| {
            ApiError::new(
                StatusCode::GATEWAY_TIMEOUT,
                "TIMEOUT",
                format!(
                    "the check took longer than {} seconds",
                    state.config.request_timeout.as_secs_f32()
                ),
            )
        })?
        .map_err(map_check_error)?;
    Ok(Json(report))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code_and_status(error: RpcError) -> (StatusCode, &'static str) {
        let api = map_check_error(CheckError::Rpc(error));
        (api.status, api.code)
    }

    #[test]
    fn retention_errors_are_422() {
        let old = RpcError::OutOfRetention {
            from: 1,
            to: 2,
            oldest: 10,
            latest: 20,
        };
        assert_eq!(
            code_and_status(old),
            (StatusCode::UNPROCESSABLE_ENTITY, "OUT_OF_RETENTION")
        );
        let rejected =
            RpcError::RetentionRejected("startLedger must be within the ledger range".into());
        assert_eq!(
            code_and_status(rejected),
            (StatusCode::UNPROCESSABLE_ENTITY, "OUT_OF_RETENTION")
        );
    }

    #[test]
    fn rpc_failures_are_502_with_specific_codes() {
        assert_eq!(
            code_and_status(RpcError::Network("reset".into())),
            (StatusCode::BAD_GATEWAY, "RPC_UNAVAILABLE")
        );
        assert_eq!(
            code_and_status(RpcError::HttpStatus(503)),
            (StatusCode::BAD_GATEWAY, "RPC_UNAVAILABLE")
        );
        let json_rpc = RpcError::JsonRpc {
            code: -32602,
            message: "filter 1 invalid".into(),
        };
        assert_eq!(
            code_and_status(json_rpc),
            (StatusCode::BAD_GATEWAY, "RPC_ERROR")
        );
        assert_eq!(
            code_and_status(RpcError::InvalidResponse("x".into())),
            (StatusCode::BAD_GATEWAY, "RPC_BAD_RESPONSE")
        );
    }

    #[test]
    fn invalid_range_is_a_400_and_message_is_kept() {
        let api = map_check_error(CheckError::Rpc(RpcError::InvalidRange(
            "from (5) is greater than to (1)".into(),
        )));
        assert_eq!(
            (api.status, api.code),
            (StatusCode::BAD_REQUEST, "VALIDATION_ERROR")
        );
        assert_eq!(
            api.message,
            "invalid ledger range: from (5) is greater than to (1)"
        );
    }
}
