//! Every failure must come back as `{"code": ..., "message": ...}` JSON.

mod common;

use axum::http::StatusCode;
use serde_json::json;

#[tokio::test]
async fn unknown_route_returns_structured_404() {
    let (status, body) = common::send(common::default_app(), "GET", "/v1/does-not-exist").await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        body,
        json!({ "code": "NOT_FOUND", "message": "no route for GET /v1/does-not-exist" })
    );
}

#[tokio::test]
async fn wrong_method_returns_structured_405() {
    let (status, body) = common::send(common::default_app(), "POST", "/v1/health").await;

    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(
        body,
        json!({ "code": "METHOD_NOT_ALLOWED", "message": "POST is not allowed on /v1/health" })
    );
}
