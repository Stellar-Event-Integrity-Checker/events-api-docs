# RPC providers

`events-core` works with any server that implements the
[Stellar RPC API](https://developers.stellar.org/docs/data/apis/rpc) methods
`getHealth`, `getEvents` and `getTransactions`. This page collects what we
know about public providers: how much history they keep and whether they
have been verified with this tool.

**This table is meant to grow.** If you run a check against a provider, add
or update its row (see [How to add a provider](#how-to-add-a-provider)).

## Public endpoints

The endpoints below are the publicly accessible ones listed in the Stellar
docs ([RPC providers](https://developers.stellar.org/docs/data/apis/rpc/providers)).
The "Probe" column is the result of calling `getHealth` and
`getVersionInfo` on 2026-12-04.

| Provider | Network | URL | On the API's default allowlist | Probe (2026-12-04) | History window | Verified with events-core |
|---|---|---|---|---|---|---|
| SDF | Testnet | `https://soroban-testnet.stellar.org` | yes | healthy, stellar-rpc 30.0.1 | 120960 ledgers (~7 days) | yes, 2026-12-04, clean ([example report](https://github.com/Stellar-Event-Integrity-Checker/events-core/blob/main/docs/example-report.md)) |
| Gateway | Testnet | `https://soroban-rpc.testnet.stellar.gateway.fm` | yes | healthy, stellar-rpc 30.0.1 | 120960 ledgers | not yet |
| Nodies | Testnet | `https://stellar-soroban-testnet-public.nodies.app` | yes | did not answer | unknown | not yet |
| Gateway | Mainnet | `https://soroban-rpc.mainnet.stellar.gateway.fm` | yes | healthy, stellar-rpc 30.0.1 | 120960 ledgers | not yet |
| sorobanrpc.com | Mainnet | `https://mainnet.sorobanrpc.com` | yes | healthy, stellar-rpc 30.0.1 | 120960 ledgers | not yet |
| Nodies | Mainnet | `https://stellar-soroban-public.nodies.app` | yes | did not answer | unknown | not yet |
| Lightsail Network (Quasar) | Mainnet | `https://rpc.lightsail.network` | yes | healthy, stellar-rpc 30.0.1 | 120960 ledgers | not yet |

The Stellar docs list SDF public endpoints for Futurenet and Testnet only; for
mainnet use one of the providers above or run your own.

### About long history ("archive") RPCs

Some providers offer "RPC Archive" or "Full Archive RPC" endpoints. At the
time of writing, the Stellar docs say only the `getLedgers` method supports
full history on these. `events-core` needs `getEvents` and
`getTransactions`, so archive endpoints do not by themselves let you audit
old ranges such as the 2025 archival window. Check the provider's docs and
add what you find to the table.

## Using a provider with the API

The hosted API only calls hosts on its allowlist, so it cannot be used to
send requests to arbitrary servers. The default list is the "yes" rows
above. Operators change it with the `RPC_ALLOWLIST` environment variable
(comma-separated host names, optionally with a port):

```bash
RPC_ALLOWLIST="soroban-testnet.stellar.org,my-rpc.example.com" cargo run
```

Providers that need an API key in the URL path work as long as their host is
allowed. Do not send private keys to a shared API instance: run your own.

## How to add a provider

1. Check that it is healthy and see its history window:

   ```bash
   curl -s -X POST <URL> -H 'Content-Type: application/json' \
     -d '{"jsonrpc":"2.0","id":1,"method":"getHealth"}'
   ```

   Copy `ledgerRetentionWindow` (or `latestLedger - oldestLedger`).
2. Run a check on a recent range of a busy contract (for example the native
   XLM token on that network) and keep the Markdown report:

   ```bash
   events-core check --rpc <URL> --contract <C...> \
     --from <LEDGER> --to <LEDGER> --format md --output report.md
   ```
3. Add or update the row: date, result (clean, or the finding counts) and a
   link to the report if you publish it (a gist is fine).
4. Open a pull request that changes only this file. See
   [CONTRIBUTING.md](../CONTRIBUTING.md).
