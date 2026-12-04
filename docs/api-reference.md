# API reference

The events API is a small HTTP service around
[events-core](https://github.com/Stellar-Event-Integrity-Checker/events-core).
All bodies are JSON. All paths start with `/v1`.

| Method | Path | Purpose |
|---|---|---|
| `GET` | `/v1/health` | Is the service up? |
| `POST` | `/v1/check` | Run an event completeness check |

---

## `GET /v1/health`

A liveness check for load balancers and uptime monitors. It does not call
any Stellar RPC and is never rate limited.

**Response `200`**

```json
{ "status": "ok", "version": "0.1.0" }
```

| Field | Type | Meaning |
|---|---|---|
| `status` | string | Always `"ok"` when the service answers |
| `version` | string | Version of the running service |

---

## `POST /v1/check`

Compare `getEvents` with transaction metadata for one contract and range.

**Request body**

```json
{
  "rpc_url": "https://soroban-testnet.stellar.org",
  "contract_id": "CB4AKMZANAGL7VLHPWMEAUC6YYAXJPROMLBHKJNOEAMHUEYRLR2DYKAG",
  "from_ledger": 6074300,
  "to_ledger": 6074390
}
```

| Field | Type | Rules |
|---|---|---|
| `rpc_url` | string | Must be a valid `https` URL whose host is on the server's allowlist (see [RPC providers](rpc-providers.md)) |
| `contract_id` | string | Starts with `C`, exactly 56 characters, letters `A-Z` and digits `2-7` |
| `from_ledger` | integer | At least 1 |
| `to_ledger` | integer | At least `from_ledger`; inclusive; at most 5000 ledgers in total |

The range must also be inside the RPC's history window, which the service
checks with `getHealth` before doing any work.

**Response `200`**: the report. This one is real (testnet, 2026-12-04):

```json
{
  "contract_id": "CB4AKMZANAGL7VLHPWMEAUC6YYAXJPROMLBHKJNOEAMHUEYRLR2DYKAG",
  "rpc_url": "https://soroban-testnet.stellar.org",
  "from_ledger": 6074300,
  "to_ledger": 6074390,
  "transactions_scanned": 1829,
  "rpc_events": 15,
  "meta_events": 15,
  "summary": {
    "missing_in_rpc": 0,
    "missing_in_meta": 0,
    "duplicate": 0,
    "out_of_order": 0
  },
  "findings": []
}
```

| Field | Type | Meaning |
|---|---|---|
| `contract_id`, `rpc_url`, `from_ledger`, `to_ledger` | | Echo of what was checked |
| `transactions_scanned` | integer | Transactions whose metadata was decoded |
| `rpc_events` | integer | Events returned by `getEvents` |
| `meta_events` | integer | Events found in transaction metadata |
| `summary` | object | Number of findings per kind |
| `findings` | array | One object per difference, sorted by ledger, event id, kind |

Each finding:

```json
{
  "kind": "MISSING_IN_RPC",
  "ledger": 6074309,
  "tx_hash": "8dd47e7fbb8c7465de5f99e842884de6f4df4424115a29aa1e73166ee774a21c",
  "event_id": "0026088958500798464-0000000010",
  "event_index": 10,
  "detail": "event is in the transaction metadata but getEvents did not return it"
}
```

`kind` is one of `MISSING_IN_RPC`, `MISSING_IN_META`, `DUPLICATE`,
`OUT_OF_ORDER`; see [Finding types](finding-types.md). A `200` with findings
is a successful check that found problems; it is not an error.

**Example**

```bash
curl -s -X POST http://localhost:8080/v1/check \
  -H 'Content-Type: application/json' \
  -d '{"rpc_url":"https://soroban-testnet.stellar.org","contract_id":"CB4AKMZANAGL7VLHPWMEAUC6YYAXJPROMLBHKJNOEAMHUEYRLR2DYKAG","from_ledger":6074300,"to_ledger":6074390}'
```

---

## Errors

Every error has the same body:

```json
{ "code": "VALIDATION_ERROR", "message": "contract_id must be 56 characters, got 5" }
```

`code` is stable: match on it in your code. `message` is for people and may
change.

| HTTP | `code` | When |
|---|---|---|
| 400 | `INVALID_JSON` | The body is not JSON, or a field is missing or has the wrong type |
| 400 | `VALIDATION_ERROR` | A field breaks a rule above (bad contract ID, range too long, URL not https or not allowed) |
| 404 | `NOT_FOUND` | No such path |
| 405 | `METHOD_NOT_ALLOWED` | Wrong method for the path (the `Allow` header lists the right ones) |
| 422 | `OUT_OF_RETENTION` | The range is outside the RPC's history window |
| 429 | `RATE_LIMITED` | Too many checks from your IP; wait `Retry-After` seconds |
| 500 | `INTERNAL` | Unexpected server problem |
| 502 | `RPC_UNAVAILABLE` | The RPC could not be reached or answered with an HTTP error |
| 502 | `RPC_ERROR` | The RPC answered with a JSON-RPC error |
| 502 | `RPC_BAD_RESPONSE` | The RPC's answer (or a transaction's metadata) could not be read |
| 504 | `TIMEOUT` | The check took longer than the server's time limit |

## Limits

| Limit | Default | Server setting |
|---|---|---|
| Ledgers per check | 5000 | fixed |
| Checks per IP per minute | 30 | `RATE_LIMIT_PER_MINUTE` |
| Time per check | 60 s | `REQUEST_TIMEOUT_SECS` |

When rate limited, the `Retry-After` response header says how many seconds
to wait.

## Browser use (CORS)

Browsers may call the API from another origin only if the server lists that
origin in `CORS_ALLOWED_ORIGINS`. Without it, no CORS headers are sent.

## Server configuration

| Variable | Default | Meaning |
|---|---|---|
| `HOST` | `0.0.0.0` | Address to listen on |
| `PORT` | `8080` | Port to listen on |
| `RPC_ALLOWLIST` | public testnet + mainnet RPC hosts | Comma-separated hosts `rpc_url` may use |
| `CORS_ALLOWED_ORIGINS` | none | Comma-separated browser origins, or `*` |
| `RATE_LIMIT_PER_MINUTE` | `30` | Checks per client IP per minute |
| `REQUEST_TIMEOUT_SECS` | `60` | Time limit per check |
| `RUST_LOG` | `info` | Log level |
