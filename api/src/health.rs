//! `GET /v1/health`: is the service up?
//!
//! This is a liveness check for load balancers, Docker and uptime monitors.
//! It deliberately does not call any Stellar RPC: a slow or broken RPC
//! provider should not make our own service look dead.

use axum::Json;
use serde::{Deserialize, Serialize};

/// The JSON body returned by the health check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HealthResponse {
    /// Always "ok" when the service can answer at all.
    pub status: String,
    /// Version of this service, from `Cargo.toml`, to see what is deployed.
    pub version: String,
}

/// Handler for `GET /v1/health`.
pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}
