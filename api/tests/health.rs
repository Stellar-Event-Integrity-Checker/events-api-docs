//! Tests for `GET /v1/health`.

mod common;

use axum::http::StatusCode;
use serde_json::json;

#[tokio::test]
async fn health_returns_ok_and_version() {
    let (status, body) = common::send(common::default_app(), "GET", "/v1/health").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({ "status": "ok", "version": env!("CARGO_PKG_VERSION") })
    );
}

#[tokio::test]
async fn health_is_only_under_v1() {
    let (status, body) = common::send(common::default_app(), "GET", "/health").await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "NOT_FOUND");
}
