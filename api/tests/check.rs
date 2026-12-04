//! Tests for `POST /v1/check` input handling (no RPC is contacted).

mod common;

use axum::http::StatusCode;
use serde_json::json;

const CONTRACT: &str = "CB4AKMZANAGL7VLHPWMEAUC6YYAXJPROMLBHKJNOEAMHUEYRLR2DYKAG";

/// POST a check request body to the default app.
async fn check(body: serde_json::Value) -> (StatusCode, serde_json::Value) {
    common::post_json(common::default_app(), "/v1/check", &body.to_string()).await
}

#[tokio::test]
async fn broken_json_is_a_structured_400() {
    let (status, body) = common::post_json(common::default_app(), "/v1/check", "{not json").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "INVALID_JSON");
}

#[tokio::test]
async fn missing_field_is_a_structured_400() {
    let (status, body) = check(json!({ "rpc_url": "https://soroban-testnet.stellar.org" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "INVALID_JSON");
    assert!(body["message"].as_str().unwrap().contains("contract_id"));
}

#[tokio::test]
async fn rpc_off_the_allowlist_is_rejected() {
    let (status, body) = check(json!({
        "rpc_url": "https://evil.example.com", "contract_id": CONTRACT, "from_ledger": 1, "to_ledger": 2
    }))
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "VALIDATION_ERROR");
    assert!(body["message"].as_str().unwrap().contains("allowlist"));
}

#[tokio::test]
async fn bad_contract_and_long_range_are_rejected() {
    let base = json!({ "rpc_url": "https://soroban-testnet.stellar.org", "contract_id": CONTRACT, "from_ledger": 1, "to_ledger": 2 });

    let mut bad_contract = base.clone();
    bad_contract["contract_id"] = json!("GABC");
    let (status, body) = check(bad_contract).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["message"].as_str().unwrap().contains("contract_id"));

    let mut long_range = base;
    long_range["to_ledger"] = json!(9000);
    let (status, body) = check(long_range).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["message"]
        .as_str()
        .unwrap()
        .contains("maximum is 5000"));
}

#[tokio::test]
async fn get_is_not_allowed_on_check() {
    let (status, body) = common::send(common::default_app(), "GET", "/v1/check").await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(body["code"], "METHOD_NOT_ALLOWED");
}
