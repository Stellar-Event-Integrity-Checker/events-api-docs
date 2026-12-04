//! CORS: only configured browser origins get permission headers.

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use events_api::config::Config;
use tower::ServiceExt;

/// Send a browser preflight (`OPTIONS`) for a POST to /v1/check from `origin`
/// and return the `access-control-allow-origin` header, if any.
async fn preflight(cors_env: Option<&str>, origin: &str) -> (StatusCode, Option<String>) {
    let config = Config::from_lookup(|name| match name {
        "CORS_ALLOWED_ORIGINS" => cors_env.map(str::to_string),
        _ => None,
    })
    .unwrap();
    let request = Request::builder()
        .method("OPTIONS")
        .uri("/v1/check")
        .header("origin", origin)
        .header("access-control-request-method", "POST")
        .header("access-control-request-headers", "content-type")
        .body(Body::empty())
        .unwrap();
    let response = common::app_with_config(config)
        .oneshot(request)
        .await
        .unwrap();
    let allowed = response
        .headers()
        .get("access-control-allow-origin")
        .map(|v| v.to_str().unwrap().to_string());
    (response.status(), allowed)
}

#[tokio::test]
async fn configured_origin_is_allowed() {
    let (status, allowed) = preflight(Some("https://web.example"), "https://web.example").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(allowed.as_deref(), Some("https://web.example"));
}

#[tokio::test]
async fn other_origin_gets_no_permission() {
    let (_, allowed) = preflight(Some("https://web.example"), "https://evil.example").await;
    assert_eq!(allowed, None);
}

#[tokio::test]
async fn no_cors_headers_by_default() {
    let (_, allowed) = preflight(None, "https://web.example").await;
    assert_eq!(allowed, None);
}

#[tokio::test]
async fn star_allows_any_origin() {
    let (_, allowed) = preflight(Some("*"), "https://anything.example").await;
    assert_eq!(allowed.as_deref(), Some("*"));
}
