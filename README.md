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
