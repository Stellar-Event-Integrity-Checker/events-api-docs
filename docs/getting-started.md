# Getting started

This project checks whether the events a Soroban smart contract emitted were
all delivered by Stellar RPC's `getEvents`. You can run the check three ways:
from the command line, through the HTTP API, or from your own Rust code.

## What you need

- A **contract ID**: the contract's address, a 56-character string starting
  with `C`, for example `CB4AKMZANAGL7VLHPWMEAUC6YYAXJPROMLBHKJNOEAMHUEYRLR2DYKAG`.
- A **ledger range**: the first and last ledger to check (both included).
- A **Stellar RPC URL**, for example `https://soroban-testnet.stellar.org`.

RPC servers only keep recent history (by default 120960 ledgers, about 7
days). Your range must fall inside the server's window. To find it, ask the
server:

```bash
curl -s -X POST https://soroban-testnet.stellar.org \
  -H 'Content-Type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"getHealth"}'
```

The answer contains `oldestLedger` and `latestLedger`. Pick a range between
them; a few hundred ledgers is a good first try.

## Option 1: the command line

Install [Rust](https://rustup.rs), then:

```bash
git clone https://github.com/Stellar-Event-Integrity-Checker/events-core
cd events-core
cargo run --release -- check \
  --rpc https://soroban-testnet.stellar.org \
  --contract CB4AKMZANAGL7VLHPWMEAUC6YYAXJPROMLBHKJNOEAMHUEYRLR2DYKAG \
  --from 6075156 --to 6075255
```

Replace the ledgers with a recent range. The output looks like this:

```text
contract: CB4AKMZANAGL7VLHPWMEAUC6YYAXJPROMLBHKJNOEAMHUEYRLR2DYKAG
rpc:      https://soroban-testnet.stellar.org
ledgers:  6075156..=6075255
scanned:  1883 transactions, 16 events from getEvents, 16 events from metadata

OK: getEvents and transaction metadata agree.
```

Add `--format md` or `--format json` to also save the full report to a file.
The exit code is `0` when both sources agree, `2` when there are findings and
`1` when the check could not run, so you can use it in scripts and CI.

## Option 2: the HTTP API

Send the same information as JSON to `POST /v1/check`:

```bash
curl -s -X POST http://localhost:8080/v1/check \
  -H 'Content-Type: application/json' \
  -d '{
        "rpc_url": "https://soroban-testnet.stellar.org",
        "contract_id": "CB4AKMZANAGL7VLHPWMEAUC6YYAXJPROMLBHKJNOEAMHUEYRLR2DYKAG",
        "from_ledger": 6075156,
        "to_ledger": 6075255
      }'
```

The answer is the full report as JSON. To run the API yourself, see the
[README](../README.md); every field and error is described in the
[API reference](api-reference.md).

## Option 3: the Rust library

```toml
[dependencies]
events-core = { git = "https://github.com/Stellar-Event-Integrity-Checker/events-core" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

```rust
use events_core::{check, rpc::RpcClient};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = RpcClient::new("https://soroban-testnet.stellar.org")?;
    let report = check(&client, "CB4AKMZANAGL7VLHPWMEAUC6YYAXJPROMLBHKJNOEAMHUEYRLR2DYKAG", 6075156, 6075255).await?;
    println!("{}", report.to_text());
    Ok(())
}
```

## Next steps

- [How reconciliation works](how-reconciliation-works.md): what the tool
  compares and why that catches missing events.
- [Finding types](finding-types.md): what each result means and what to do.
- [Verify your indexer](verify-your-indexer.md): use the tool to audit your
  own database.
