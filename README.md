# events-api-docs

[![CI](https://github.com/Stellar-Event-Integrity-Checker/events-api-docs/actions/workflows/ci.yml/badge.svg)](https://github.com/Stellar-Event-Integrity-Checker/events-api-docs/actions/workflows/ci.yml)

The HTTP API and the documentation of the
[Stellar Event Integrity Checker](https://github.com/Stellar-Event-Integrity-Checker):
tools that check whether Stellar RPC `getEvents` returned every event a
Soroban contract emitted, by comparing it with transaction metadata.

| Folder | What | Who works on it |
|---|---|---|
| [`docs/`](docs/README.md) | Guides, finding types, RPC provider table, API reference | Contributors welcome |
| `api/` | Rust/Axum service wrapping [events-core](https://github.com/Stellar-Event-Integrity-Checker/events-core) | Maintainers only |

New here? Start with [docs/getting-started.md](docs/getting-started.md).

## The API in one minute

```bash
curl -s -X POST http://localhost:8080/v1/check \
  -H 'Content-Type: application/json' \
  -d '{"rpc_url":"https://soroban-testnet.stellar.org",
       "contract_id":"CB4AKMZANAGL7VLHPWMEAUC6YYAXJPROMLBHKJNOEAMHUEYRLR2DYKAG",
       "from_ledger":6074300,"to_ledger":6074390}'
```

| Endpoint | Purpose |
|---|---|
| `GET /v1/health` | Liveness check |
| `POST /v1/check` | Run a check, get the JSON report |

Errors are always `{"code": "...", "message": "..."}`. Full details:
[docs/api-reference.md](docs/api-reference.md).

## How it integrates with Stellar

The API is the network-facing part of the
[Stellar Event Integrity Checker](https://github.com/Stellar-Event-Integrity-Checker).
It never talks to Stellar itself: each check is handed to the
[events-core](https://github.com/Stellar-Event-Integrity-Checker/events-core)
library, which reads the network through
[Stellar RPC](https://developers.stellar.org/docs/data/apis/rpc). Nothing is
signed and no keys are held; the API is read-only.

```mermaid
flowchart LR
  user([User in a browser]) --> web["events-web<br/>static page"]
  dev([Developer / CI]) --> cli["events-core CLI"]
  web -- "POST /v1/check<br/>GET /v1/health" --> api["events-api<br/>Rust / Axum"]
  web -- "getLatestLedger" --> rpc[("Stellar RPC<br/>testnet / mainnet")]
  web -. "ledger and tx links" .-> expert["StellarExpert explorer"]
  api -- "events_core::check()" --> core["events-core library"]
  cli --> core
  core -- "getHealth<br/>getEvents<br/>getTransactions" --> rpc
  rpc --- net[["Stellar network<br/>ledgers + transaction metadata"]]
```

What happens on `POST /v1/check`:

1. **Validate the Stellar inputs.** `contract_id` must be a contract
   [StrKey](https://developers.stellar.org/docs/learn/fundamentals/stellar-data-structures/contracts)
   (starts with `C`, 56 characters); the range at most 5000 ledgers;
   `rpc_url` https and on the allowlist below.
2. **Check retention.** events-core calls `getHealth`; a range outside the
   RPC's `oldestLedger`..`latestLedger` window returns `422 OUT_OF_RETENTION`
   without fetching anything.
3. **Fetch both sources.** `getEvents` (contract filter, paginated) and
   `getTransactions` (paginated) for the range.
4. **Decode metadata.** Each `resultMetaXdr` (`TransactionMeta` V3, or V4 with
   [CAP-67](https://github.com/stellar/stellar-protocol/blob/master/core/cap-0067.md)
   unified events) is decoded with `stellar-xdr`, and the contract's events
   get the same `<TOID>-<index>` ids the RPC uses.
5. **Compare and answer** with the report: counts and every
   `MISSING_IN_RPC`, `MISSING_IN_META`, `DUPLICATE` or `OUT_OF_ORDER` finding.

How a Stellar RPC failure reaches the client:

| What the RPC did | API answer |
|---|---|
| Range outside its history (`getHealth` check, or its own `-32600` range error) | `422 OUT_OF_RETENTION` |
| Unreachable, or an HTTP error status (429 and 5xx are retried first) | `502 RPC_UNAVAILABLE` |
| Any other JSON-RPC error | `502 RPC_ERROR` |
| Answer that is not valid JSON or XDR | `502 RPC_BAD_RESPONSE` |
| Too slow for `REQUEST_TIMEOUT_SECS` | `504 TIMEOUT` |

### RPC allowlist (default)

The public endpoints from the
[Stellar docs](https://developers.stellar.org/docs/data/apis/rpc/providers);
change with `RPC_ALLOWLIST`. Status per provider:
[docs/rpc-providers.md](docs/rpc-providers.md).

| Network | Hosts |
|---|---|
| Testnet (`Test SDF Network ; September 2015`) | `soroban-testnet.stellar.org`, `soroban-rpc.testnet.stellar.gateway.fm`, `stellar-soroban-testnet-public.nodies.app` |
| Mainnet (`Public Global Stellar Network ; September 2015`) | `soroban-rpc.mainnet.stellar.gateway.fm`, `mainnet.sorobanrpc.com`, `stellar-soroban-public.nodies.app`, `rpc.lightsail.network` |

### Verified against the live networks (2026-12-04, protocol 30)

Both runs used the Docker image of this API, native XLM token contracts and
recent ledgers:

| Network | RPC | Contract | Ledgers | Result |
|---|---|---|---|---|
| Testnet | `soroban-testnet.stellar.org` | `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC` | 6075658–6075757 (via events-web) | 1,841 transactions, 3,431 = 3,431 events, clean |
| Mainnet | `mainnet.sorobanrpc.com` | `CAS3J7GYLGXMF6TDJBBYYSE3HQ6BBSMLNUQ34T6TZMYMW2EVH34XOWMA` | 65823387–65823391 | 1,882 transactions, 2,715 = 2,715 events, clean |

## Run it

### With Docker

```bash
docker build -t events-api .
docker run -p 8080:8080 events-api
curl http://localhost:8080/v1/health
```

### With Cargo

```bash
cd api
cargo run --release
```

`events-core` is a git dependency. To develop against a local checkout of
it instead, copy `api/.cargo/config.toml.example` to `api/.cargo/config.toml`
and adjust the path.

### Configuration

| Variable | Default | Meaning |
|---|---|---|
| `HOST` / `PORT` | `0.0.0.0` / `8080` | Listen address |
| `RPC_ALLOWLIST` | public testnet + mainnet RPC hosts | Hosts `rpc_url` may point at |
| `CORS_ALLOWED_ORIGINS` | none | Browser origins allowed (e.g. the web app), or `*` |
| `RATE_LIMIT_PER_MINUTE` | `30` | `POST /v1/check` per client IP per minute |
| `REQUEST_TIMEOUT_SECS` | `60` | Time limit per check |
| `RUST_LOG` | `info` | Log level |

The server stops cleanly on Ctrl-C and `SIGTERM` (`docker stop`).

### Deployment notes

- **Rate limiting uses the TCP peer address.** Behind a reverse proxy or
  load balancer every request appears to come from the proxy, so all clients
  share one limit. Put the limit in the proxy instead, or raise
  `RATE_LIMIT_PER_MINUTE`.
- **The allowlist protects you.** Without it, anyone could make the server
  send requests to any host, including internal ones. Keep it to RPC
  providers you trust.
- Counts are kept in memory, per instance.

## Development

```bash
cd api
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

Integration tests run the real router against a fake RPC
([wiremock](https://crates.io/crates/wiremock)) that replays testnet
responses recorded by events-core (`api/tests/fixtures/rpc/`). One test also
starts the compiled server and stops it with `SIGTERM`.

| Path | Contents |
|---|---|
| `api/src/lib.rs` | Router, app state, rate-limit middleware, CORS |
| `api/src/check.rs` | `POST /v1/check` and error mapping |
| `api/src/validate.rs` | Contract ID, range and RPC URL checks |
| `api/src/ratelimit.rs` | Per-IP fixed-window limiter |
| `api/src/config.rs` | Environment variables |
| `api/src/error.rs` | The `{code, message}` error type |
| `api/src/health.rs` | `GET /v1/health` |
| `api/src/main.rs` | Server startup and graceful shutdown |

## Contributing

Contributions to `docs/` are welcome; the API is maintained by the core
team. See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT
