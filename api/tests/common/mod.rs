//! Helpers shared by the integration tests.
//!
//! Each test file compiles this module separately and uses only some of the
//! helpers, hence `allow(dead_code)`.
#![allow(dead_code)]

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use events_api::config::Config;
use events_api::{app, AppState};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

/// The router with the default configuration (no environment variables).
pub fn default_app() -> Router {
    app(AppState::new(Config::from_lookup(|_| None).unwrap()))
}

/// The router configured to accept a plain-http fake RPC at `host_and_port`.
pub fn app_with_fake_rpc(host_and_port: &str) -> Router {
    let mut config = Config::from_lookup(|_| None).unwrap();
    config.rpc_allowlist = vec![host_and_port.to_string()];
    app_with_config(config)
}

/// Like [`app_with_fake_rpc`] but with a custom config (allowlist included).
pub fn app_with_config(config: Config) -> Router {
    let mut state = AppState::new(config);
    state.require_https = false;
    app(state)
}

/// Send one request and return the status and the body parsed as JSON. No
/// network port is opened: `oneshot` calls the router directly, exactly as
/// the real server would.
pub async fn send_request(app: Router, request: Request<Body>) -> (StatusCode, Value) {
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let json: Value = serde_json::from_slice(&bytes).unwrap_or_else(|e| {
        panic!(
            "body is not JSON ({e}): {}",
            String::from_utf8_lossy(&bytes)
        )
    });
    (status, json)
}

/// Send a request with an empty body.
pub async fn send(app: Router, method: &str, uri: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    send_request(app, request).await
}

/// POST `body` (any text, so tests can send broken JSON too) to `uri`.
pub async fn post_json(app: Router, uri: &str, body: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    send_request(app, request).await
}
