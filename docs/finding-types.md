# Finding types

Every difference between `getEvents` (source A) and transaction metadata
(source B) is reported as a **finding**. Each finding has:

| Field | Meaning |
|---|---|
| `kind` | One of the four kinds below |
| `ledger` | Ledger sequence number of the event |
| `tx_hash` | Hash of the transaction that emitted it |
| `event_id` | The RPC-style id, `<TOID>-<event index>` |
| `event_index` | The number after the hyphen |
| `detail` | A sentence explaining the problem |

A report with no findings means both sources agree for that contract and
range.

The examples below use real data from Stellar testnet, ledger 6074309. The
contract is the native XLM token
(`CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC`), which had 56
events in that ledger.

---

## `MISSING_IN_RPC`

**The event is in the transaction metadata, but `getEvents` did not return
it.** This is the most serious finding: anything built on the event feed
(your indexer, a dashboard, a wallet balance) is missing this event.

### Worked example

The XLM token's 11th event in the ledger is a `fee` event charged before any
transaction ran (stage `BeforeAllTxs`):

- ledger `6074309`
- transaction `8dd47e7fbb8c7465de5f99e842884de6f4df4424115a29aa1e73166ee774a21c`
- event id `0026088958500798464-0000000010`

Suppose the RPC returned the other 55 events but not this one. The metadata
of that transaction still contains the event, so the tool computes the same
id for it, finds no match in source A and reports:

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

The API test suite runs exactly this scenario against the recorded testnet
responses (`api/tests/check_with_rpc.rs`).

### What to do

1. Re-run the check once. A range near the edge of the RPC's history window
   can change between runs.
2. Run it against a second RPC provider (see [RPC providers](rpc-providers.md)).
   If only one provider misses the event, report it to that provider.
3. If you run an indexer, backfill this event from the transaction's
   metadata (see [Verify your indexer](verify-your-indexer.md)).

---

## `MISSING_IN_META`

**`getEvents` returned the event, but it is not in the transaction
metadata.** Either the RPC reports an event that did not happen, or the event
id rules disagree with the RPC's.

### Worked example

Suppose `getEvents` returned an event with id
`0026088958500798464-0000000056` in transaction
`7dc2a13cc7f36a56d4e467e0c4a3b4016ef6cf281d6e4d1a18ea2a589b867523`. The
ledger's metadata only produces `BeforeAllTxs` indexes up to the number of
fee events actually charged, so no event in source B has that id:

```json
{
  "kind": "MISSING_IN_META",
  "ledger": 6074309,
  "tx_hash": "7dc2a13cc7f36a56d4e467e0c4a3b4016ef6cf281d6e4d1a18ea2a589b867523",
  "event_id": "0026088958500798464-0000000056",
  "event_index": 56,
  "detail": "getEvents returned this event but it is not in the transaction metadata"
}
```

### What to do

This is rare and worth a bug report. Open an issue on
[events-core](https://github.com/Stellar-Event-Integrity-Checker/events-core/issues)
with the JSON report: it may be a new kind of event whose id rule the tool
does not know yet (for example after a protocol upgrade).

---

## `DUPLICATE`

**One source returned the same event more than once.** In `getEvents` this
usually means pagination overlapped: the last event of one page came back
again as the first event of the next. An indexer that does not deduplicate
would count it twice (double-counted transfers, wrong balances).

### Worked example

A client fetches the test contract
`CB4AKMZANAGL7VLHPWMEAUC6YYAXJPROMLBHKJNOEAMHUEYRLR2DYKAG` four events per
page. If it resumed from the wrong cursor, the event
`0026088958500851712-0000000000` (transaction `14194135d4751a11...`) could
appear at the end of page 1 and again at the start of page 2:

```json
{
  "kind": "DUPLICATE",
  "ledger": 6074309,
  "tx_hash": "14194135d4751a11e32be08b6bf67bf59df950c216c8e1b99424523f676d9aa3",
  "event_id": "0026088958500851712-0000000000",
  "event_index": 0,
  "detail": "getEvents returned this event 2 times"
}
```

The same event can also be `MISSING` in the other direction at the same
time; each problem gets its own finding.

### What to do

Deduplicate on the event id, as the Stellar RPC documentation recommends for
anyone making several `getEvents` requests. A duplicate in the metadata
("contains this event id N times") points to a bug in the tool: please
report it.

---

## `OUT_OF_ORDER`

**`getEvents` returned an event after one that should come later.** The RPC
returns events in id order (ledger, then transaction, then operation, then
event index). Ids are zero-padded, so comparing them as text gives that same
order.

### Worked example

If `getEvents` returned `0026088958500839424-0000000000` (transaction
position 10) *after* `0026088958500851712-0000000000` (position 13):

```json
{
  "kind": "OUT_OF_ORDER",
  "ledger": 6074309,
  "tx_hash": "e9a88abd0a0d5ecfe7872da2810c0661d577923b4a49b2fba56b77c6b0ef57f8",
  "event_id": "0026088958500839424-0000000000",
  "event_index": 0,
  "detail": "getEvents returned this event after 0026088958500851712-0000000000"
}
```

### What to do

Ordering matters for anything that replays events as state changes (for
example "balance after each transfer"). If you see this, sort by event id
before processing, and report it to the RPC provider.

---

## Reading the summary

Reports also include counts per kind:

```json
"summary": { "missing_in_rpc": 1, "missing_in_meta": 0, "duplicate": 0, "out_of_order": 0 }
```

Findings are sorted by ledger, then event id, then kind, so the same input
always gives the same report.
