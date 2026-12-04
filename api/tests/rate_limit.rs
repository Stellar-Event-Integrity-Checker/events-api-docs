//! Per-IP rate limiting of `POST /v1/check`.

mod common;

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{Request, StatusCode};
use axum::Router;
use events_api::config::Config;
use http_body_util::BodyExt;
use tower::ServiceExt;

/// An app allowing 2 checks per minute, where every request appears to come
/// from `client` (as the real server's connect info would report).
fn app_from(client: &str) -> Router {
    let config =
        Config::from_lookup(|name| (name == "RATE_LIMIT_PER_MINUTE").then(|| "2".to_string()))
            .unwrap();
    let addr: SocketAddr = client.parse().unwrap();
    common::app_with_config(config).layer(MockConnectInfo(addr))
}

/// POST an (invalid, so cheap) check request; return status, Retry-After and body.
async fn post(app: Router) -> (StatusCode, Option<String>, serde_json::Value) {
    let request = Request::post("/v1/check")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let retry_after = response
        .headers()
        .get("retry-after")
        .map(|v| v.to_str().unwrap().to_string());
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, retry_after, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn third_request_in_a_minute_is_refused() {
    let app = app_from("203.0.113.7:50000");
    assert_eq!(post(app.clone()).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(post(app.clone()).await.0, StatusCode::BAD_REQUEST);

    let (status, retry_after, body) = post(app).await;

    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["code"], "RATE_LIMITED");
    assert!(body["message"].as_str().unwrap().contains("203.0.113.7"));
    let seconds: u64 = retry_after.unwrap().parse().unwrap();
    assert!((1..=60).contains(&seconds));
}

#[tokio::test]
async fn health_is_never_rate_limited() {
    let app = app_from("203.0.113.8:50000");
    for _ in 0..5 {
        let (status, _) = common::send(app.clone(), "GET", "/v1/health").await;
        assert_eq!(status, StatusCode::OK);
    }
}
