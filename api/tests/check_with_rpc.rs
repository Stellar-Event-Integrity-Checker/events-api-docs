//! `POST /v1/check` end to end, against a fake RPC (wiremock) that replays
//! real testnet responses for ledger 6074309 (see `tests/fixtures/rpc/`).

mod common;

use axum::http::StatusCode;
use serde_json::{json, Value};
use wiremock::matchers::{body_partial_json, method};
use wiremock::{Mock, MockServer, ResponseTemplate};

const XLM_SAC: &str = "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC";

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/rpc/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"))
}

/// Answer every request whose body contains `matcher` with `body`.
async fn serve(server: &MockServer, matcher: Value, body: String) {
    Mock::given(method("POST"))
        .and(body_partial_json(matcher))
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "application/json"))
        .mount(server)
        .await;
}

/// A fake RPC with the recorded answers; `events` is the getEvents answer.
async fn fake_rpc(events: String) -> MockServer {
    let server = MockServer::start().await;
    serve(
        &server,
        json!({ "method": "getHealth" }),
        fixture("get_health.json"),
    )
    .await;
    serve(&server, json!({ "method": "getEvents" }), events).await;
    serve(
        &server,
        json!({ "method": "getTransactions", "params": { "startLedger": 6074309 } }),
        fixture("get_transactions_page_1.json"),
    )
    .await;
    serve(
        &server,
        json!({ "params": { "pagination": { "cursor": "26088958500839425" } } }),
        fixture("get_transactions_page_2.json"),
    )
    .await;
    serve(
        &server,
        json!({ "params": { "pagination": { "cursor": "26088958500880385" } } }),
        fixture("get_transactions_page_3.json"),
    )
    .await;
    server
}

/// POST a check for the XLM token over `from..=to` to an app that allows `server`.
async fn check(server: &MockServer, from: u32, to: u32) -> (StatusCode, Value) {
    let host = server.address().to_string();
    let body = json!({ "rpc_url": server.uri(), "contract_id": XLM_SAC, "from_ledger": from, "to_ledger": to });
    common::post_json(
        common::app_with_fake_rpc(&host),
        "/v1/check",
        &body.to_string(),
    )
    .await
}

#[tokio::test]
async fn clean_ledger_returns_a_clean_report() {
    let server = fake_rpc(fixture("get_events_xlm_sac_one_ledger.json")).await;

    let (status, report) = check(&server, 6074309, 6074309).await;

    assert_eq!(status, StatusCode::OK, "{report}");
    assert_eq!(report["contract_id"], XLM_SAC);
    assert_eq!(report["transactions_scanned"], 29);
    assert_eq!(report["rpc_events"], 56);
    assert_eq!(report["meta_events"], 56);
    assert_eq!(report["findings"], json!([]));
}

#[tokio::test]
async fn missing_event_is_reported() {
    // The real getEvents answer with one event removed.
    let mut events: Value =
        serde_json::from_str(&fixture("get_events_xlm_sac_one_ledger.json")).unwrap();
    let dropped = events["result"]["events"]
        .as_array_mut()
        .unwrap()
        .remove(10);
    let server = fake_rpc(events.to_string()).await;

    let (status, report) = check(&server, 6074309, 6074309).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(report["summary"]["missing_in_rpc"], 1);
    let finding = &report["findings"][0];
    assert_eq!(finding["kind"], "MISSING_IN_RPC");
    assert_eq!(finding["ledger"], 6074309);
    assert_eq!(finding["tx_hash"], dropped["txHash"]);
    assert_eq!(finding["event_id"], dropped["id"]);
}

#[tokio::test]
async fn range_outside_rpc_history_is_an_error() {
    let server = fake_rpc(fixture("get_events_xlm_sac_one_ledger.json")).await;

    let (status, body) = check(&server, 10, 20).await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "OUT_OF_RETENTION");
    assert!(body["message"]
        .as_str()
        .unwrap()
        .contains("outside this RPC's history"));
}

#[tokio::test]
async fn slow_rpc_times_out_with_504() {
    // A fake RPC that takes 5 seconds to answer, and a 1 second limit.
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_delay(std::time::Duration::from_secs(5)))
        .mount(&server)
        .await;
    let mut config = events_api::config::Config::from_lookup(|_| None).unwrap();
    config.rpc_allowlist = vec![server.address().to_string()];
    config.request_timeout = std::time::Duration::from_secs(1);
    let body = json!({ "rpc_url": server.uri(), "contract_id": XLM_SAC, "from_ledger": 6074309, "to_ledger": 6074309 });

    let (status, error) = common::post_json(
        common::app_with_config(config),
        "/v1/check",
        &body.to_string(),
    )
    .await;

    assert_eq!(status, StatusCode::GATEWAY_TIMEOUT);
    assert_eq!(error["code"], "TIMEOUT");
    assert_eq!(error["message"], "the check took longer than 1 seconds");
}
