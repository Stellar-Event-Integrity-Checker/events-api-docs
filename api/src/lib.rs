//! `events-api`: an HTTP service around the `events-core` library.
//!
//! The binary (`main.rs`) only reads configuration and starts the server.
//! Everything testable lives here, so tests can build the same router the
//! server uses and send requests to it without opening a network port.
//!
//! Modules:
//! - [`config`]: settings read from environment variables.
//! - [`error`]: the `{code, message}` JSON error returned by every endpoint.
//! - [`health`]: `GET /v1/health`.
//! - [`validate`]: checks on request fields.

pub mod config;
pub mod error;
pub mod health;
pub mod validate;

use axum::http::{Method, Uri};
use axum::routing::get;
use axum::Router;

use crate::error::ApiError;

/// Build the application router with every route the service offers.
pub fn app() -> Router {
    Router::new()
        .route("/v1/health", get(health::health))
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
}

/// Answer requests that match no route with a JSON 404 instead of an
/// empty body, so clients always get the same error shape.
async fn not_found(method: Method, uri: Uri) -> ApiError {
    ApiError::not_found(format!("no route for {method} {}", uri.path()))
}

/// Answer a known path called with the wrong HTTP method with a JSON 405.
async fn method_not_allowed(method: Method, uri: Uri) -> ApiError {
    ApiError::method_not_allowed(format!("{method} is not allowed on {}", uri.path()))
}
