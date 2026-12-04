# How reconciliation works

"Reconciliation" means comparing two independent records of the same thing
and explaining every difference. Here, the thing is "the events a contract
emitted in a range of ledgers", and the two records come from Stellar RPC.

## Why two sources?

Most apps learn about contract activity from **`getEvents`**: you ask for a
contract and a ledger range and get a list of events. It is convenient, but
it is a *derived* view: the RPC builds its event index from ledger metadata
while ingesting. If that pipeline misses something, `getEvents` gives you a
complete-looking answer that is silently incomplete.

The ground truth is the **transaction metadata** (`TransactionMeta` XDR):
the full record of what each transaction did, including the events it
emitted. `getTransactions` returns it for every transaction as
`resultMetaXdr`.

If both sources list exactly the same events, you can trust the feed for
that range. If not, the differences tell you which events are missing and
where.

### This has happened

In 2025 a bug in Protocol 23's state archival feature ("Soroban Live State
Prioritization") archived outdated copies of some persistent contract data.
SDF found it on October 9, 2025; it had gone undetected for 35 days, and 478
data entries were affected
([post-mortem](https://stellar.org/blog/foundation-news/state-archival-issue-post-mortem)).
A side effect was that some events were left out of the network's ledger
metadata between Protocol 23 (ledger 58762517) and Protocol 24 (ledger
59501299). Stellar Core v24.1.0 (released November 11, 2025) guarantees a
complete event history when replaying from genesis, and SDF published
remediation steps per data source in
[Reconciling Stellar Events](https://stellar.org/blog/developers/reconciling-stellar-events).

Indexers that ingested during that window may still have gaps. Problems like
this are exactly what a second, independent source catches.

## The steps

```text
             ┌──────────────┐         ┌────────────────────┐
  contract + │  getEvents   │         │  getTransactions   │
  ledgers ──►│  (filtered)  │         │  (every tx in the  │
             └──────┬───────┘         │   ledger range)    │
                    │                 └─────────┬──────────┘
                    │                           │ decode resultMetaXdr
                    │                           │ keep this contract's events
                    ▼                           ▼
              events (A)                  events (B)
                    └──────────┬────────────────┘
                               ▼
                       compare by key ──► findings
```

1. **Check the range.** `getHealth` tells us which ledgers the RPC still has.
   Ranges outside that window stop with a clear error.
2. **Fetch source A.** `getEvents` with a `contract` filter, page by page.
3. **Fetch source B.** `getTransactions` for *every* transaction in the
   range, page by page.
4. **Decode metadata.** Each `resultMetaXdr` is decoded with the
   [`stellar-xdr`](https://crates.io/crates/stellar-xdr) crate, and the
   events emitted by our contract are pulled out.
5. **Compare** both lists and report every difference.

## Giving each event the same name in both sources

To compare, every event needs a key that both sources agree on. We use
**(ledger, transaction hash, event id)**.

The event id is the RPC's own format: a 19-digit
[TOID](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0035.md)
("total order id"), a hyphen, and a 10-digit event index, e.g.
`0026088958500839424-0000000000`. A TOID packs three numbers: the ledger
(top 32 bits), a transaction number (20 bits) and an operation number
(12 bits).

`getEvents` returns the id directly. For events found in metadata, the tool
computes the id the same way the RPC does:

| Where the event is in the metadata | TOID transaction part | TOID operation part | Event index |
|---|---|---|---|
| Emitted by operation *i* (its *j*-th event) | the transaction's position in the ledger (1-based) | *i* | *j* |
| Transaction-level, stage `BeforeAllTxs` (e.g. fees charged) | 0 | 0 | counted across the whole ledger |
| Transaction-level, stage `AfterTx` (e.g. fee refunds) | the transaction's position | 4095 | counted within the transaction |
| Transaction-level, stage `AfterAllTxs` | 1048575 | 0 | counted across the whole ledger |

Transaction-level events were introduced with Protocol 23
([CAP-67](https://github.com/stellar/stellar-protocol/blob/master/core/cap-0067.md));
for example, the native XLM token emits a `fee` event for every transaction.
Because two of these counters run across the whole ledger, the tool always
fetches *all* transactions of each ledger, not just the ones that touched
your contract.

We verified these rules against real testnet data: for ledger 6074309, all
56 events of the native XLM token (every stage) and all 5 events of a test
contract got exactly the ids `getEvents` returned.

## Pagination details that matter

Missing a page would look exactly like missing events, so paging is careful:

- `getEvents` takes `startLedger` and an *exclusive* `endLedger` on the
  first request, and only a `cursor` afterwards (the RPC rejects both
  together).
- The RPC scans at most 10000 ledgers per request, so an **empty page does
  not mean "done"**. The tool reads the ledger number out of the cursor and
  keeps going until the cursor has passed the end of the range.
- `getTransactions` has no end parameter; paging stops once a transaction
  past the range appears or the cursor passes it.
- Network errors, HTTP 429 and 5xx answers are retried with exponential
  backoff.

## What the comparison produces

Each difference becomes a **finding** with the ledger, transaction hash and
event index. See [Finding types](finding-types.md) for all four kinds and
worked examples.
