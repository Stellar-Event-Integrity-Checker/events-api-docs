//! `events-api`: an HTTP service around the `events-core` library.
//!
//! The binary (`main.rs`) only reads configuration and starts the server.
//! Everything testable lives here, so tests can build the same router the
//! server uses and send requests to it without opening a network port.
//!
//! Modules:
//! - [`check`]: `POST /v1/check`.
//! - [`config`]: settings read from environment variables.
//! - [`error`]: the `{code, message}` JSON error returned by every endpoint.
//! - [`health`]: `GET /v1/health`.
//! - [`ratelimit`]: per-IP request limits.
//! - [`validate`]: checks on request fields.

pub mod check;
pub mod config;
pub mod error;
pub mod health;
pub mod ratelimit;
pub mod validate;

use std::sync::Arc;

use axum::http::{HeaderValue, Method, Uri};
use axum::routing::{get, post};
use axum::Router;

use tower_http::cors::{AllowOrigin, Any, CorsLayer};

use crate::config::Config;
use crate::error::ApiError;

/// Data every request handler can read.
#[derive(Debug, Clone)]
pub struct AppState {
    /// Settings from the environment (shared, read-only).
    pub config: Arc<Config>,
    /// Whether `rpc_url` must use https. Always true in the real server;
    /// tests turn it off to talk to a local fake RPC over plain http.
    pub require_https: bool,
}

impl AppState {
    /// State for the real server.
    pub fn new(config: Config) -> Self {
        AppState {
            config: Arc::new(config),
            require_https: true,
        }
    }
}

/// Build the application router with every route the service offers.
pub fn app(state: AppState) -> Router {
    let cors = cors_layer(&state.config.cors_allowed_origins);
    let router = Router::new()
        .route("/v1/health", get(health::health))
        .route("/v1/check", post(check::check))
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .with_state(state);
    match cors {
        Some(layer) => router.layer(layer),
        None => router,
    }
}

/// The CORS policy for the configured origins, or `None` to send no CORS
/// headers at all. Browsers may then only call the API from its own origin.
fn cors_layer(origins: &[String]) -> Option<CorsLayer> {
    if origins.is_empty() {
        return None;
    }
    let allow_origin = if origins.iter().any(|o| o == "*") {
        AllowOrigin::from(Any)
    } else {
        // Origins that are not valid header values are skipped.
        let values: Vec<HeaderValue> = origins.iter().filter_map(|o| o.parse().ok()).collect();
        AllowOrigin::list(values)
    };
    let layer = CorsLayer::new()
        .allow_origin(allow_origin)
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([axum::http::header::CONTENT_TYPE]);
    Some(layer)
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
