//! Every failure must come back as `{"code": ..., "message": ...}` JSON.

mod common;

use axum::http::StatusCode;
use events_api::app;
use serde_json::json;

#[tokio::test]
async fn unknown_route_returns_structured_404() {
    let (status, body) = common::send(app(), "GET", "/v1/does-not-exist").await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        body,
        json!({ "code": "NOT_FOUND", "message": "no route for GET /v1/does-not-exist" })
    );
}
