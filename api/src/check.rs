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
use events_core::rpc::RpcClient;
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
    let report = events_core::check(
        &client,
        &request.contract_id,
        request.from_ledger,
        request.to_ledger,
    )
    .await
    .map_err(|e| ApiError::new(StatusCode::BAD_GATEWAY, "RPC_ERROR", e.to_string()))?;
    Ok(Json(report))
}
