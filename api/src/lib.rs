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

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{RequestExt, Router};

use tower_http::cors::{AllowOrigin, Any, CorsLayer};

use crate::config::Config;
use crate::error::ApiError;
use crate::ratelimit::RateLimiter;

/// Data every request handler can read.
#[derive(Debug, Clone)]
pub struct AppState {
    /// Settings from the environment (shared, read-only).
    pub config: Arc<Config>,
    /// Whether `rpc_url` must use https. Always true in the real server;
    /// tests turn it off to talk to a local fake RPC over plain http.
    pub require_https: bool,
    /// Per-IP request counts for `POST /v1/check`.
    pub limiter: Arc<RateLimiter>,
}

impl AppState {
    /// State for the real server.
    pub fn new(config: Config) -> Self {
        let limiter = RateLimiter::new(config.rate_limit_per_minute, Duration::from_secs(60));
        AppState {
            config: Arc::new(config),
            require_https: true,
            limiter: Arc::new(limiter),
        }
    }
}

/// Build the application router with every route the service offers.
pub fn app(state: AppState) -> Router {
    let cors = cors_layer(&state.config.cors_allowed_origins);
    let router = Router::new()
        .route("/v1/health", get(health::health))
        // Only the expensive endpoint is rate limited; health checks are not.
        .route(
            "/v1/check",
            post(check::check)
                .route_layer(middleware::from_fn_with_state(state.clone(), rate_limit)),
        )
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .with_state(state);
    match cors {
        Some(layer) => router.layer(layer),
        None => router,
    }
}

/// Middleware: refuse the request with a 429 if its client IP is over the limit.
///
/// The IP comes from the TCP connection (`main.rs` serves with connect
/// info). Behind a reverse proxy every request would share the proxy's IP;
/// see the README before deploying that way.
async fn rate_limit(State(state): State<AppState>, mut request: Request, next: Next) -> Response {
    let ip = match request.extract_parts::<ConnectInfo<SocketAddr>>().await {
        Ok(ConnectInfo(addr)) => addr.ip(),
        // No connection info (only in tests that build requests by hand):
        // all such requests share one bucket.
        Err(_) => IpAddr::from([0, 0, 0, 0]),
    };
    match state.limiter.check(ip, Instant::now()) {
        Ok(()) => next.run(request).await,
        Err(wait) => {
            let seconds = wait.as_secs().max(1);
            let error = ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "RATE_LIMITED",
                format!("too many requests from {ip}; try again in {seconds} seconds"),
            );
            let mut response = error.into_response();
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
            response
        }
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
        .allow_headers([header::CONTENT_TYPE]);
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
