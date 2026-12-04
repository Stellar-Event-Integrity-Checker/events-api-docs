# Verify your indexer

If you run an indexer (a database of contract events built from
`getEvents`), this guide shows how to check it against the chain itself.

`events-core` tells you whether **the RPC's event feed** is complete. Your
indexer adds its own failure modes: a crashed worker, a skipped page, a
cursor saved before the write committed. So the full audit has two halves:

1. **RPC vs metadata**: run `events-core` on the range (this project).
2. **Your database vs the verified list**: compare what you stored with the
   events `events-core` found.

## Step 1: pick ranges to audit

Good candidates:

- **Recent ledgers**, continuously: for example, every hour audit the last
  hour (about 700 ledgers at roughly 5 seconds per ledger).
- **Incidents**: any range where your ingestion restarted, lagged or
  errored.
- **The 2025 archival window**: if you ingested during Protocol 23, the
  ledgers 58762517 to 59501299 may be missing events (see
  [How reconciliation works](how-reconciliation-works.md)). That range is
  far older than a normal RPC keeps, so you need a provider with longer
  history, or the metadata itself from
  [Galexie](https://developers.stellar.org/docs/data/indexers/build-your-own/galexie)
  exports. SDF's
  [Reconciling Stellar Events](https://stellar.org/blog/developers/reconciling-stellar-events)
  post lists the steps for each data source and links the list of affected
  ledger keys.

Ranges must fit the RPC's history window (by default about 7 days) and the
API accepts at most 5000 ledgers per request. Split long ranges into chunks.

## Step 2: get the verified event list

Run the check and save the JSON report:

```bash
events-core check \
  --rpc https://soroban-testnet.stellar.org \
  --contract CB4AKMZANAGL7VLHPWMEAUC6YYAXJPROMLBHKJNOEAMHUEYRLR2DYKAG \
  --from 6075156 --to 6075255 \
  --format json --output audit.json
echo "exit code: $?"
```

- Exit code `0` and an empty `findings` list: `getEvents` is complete for
  this range, so it is a trustworthy reference.
- Exit code `2`: read the findings first. Every `MISSING_IN_RPC` event is
  one your indexer cannot have received from `getEvents` either.

## Step 3: compare with your database

Identify events in your database by the RPC's event `id` (and keep the
`txHash` and `ledger` next to it). If you store those, the comparison is a
set difference. With PostgreSQL, for example:

```sql
-- Events the RPC returned for the range, loaded from a getEvents export
-- into a temporary table rpc_events(id text, tx_hash text, ledger int).
SELECT r.id, r.tx_hash, r.ledger
FROM rpc_events r
LEFT JOIN my_events m ON m.event_id = r.id
WHERE m.event_id IS NULL;      -- in the chain, missing from your database

SELECT m.event_id, m.ledger
FROM my_events m
LEFT JOIN rpc_events r ON r.id = m.event_id
WHERE r.id IS NULL
  AND m.ledger BETWEEN 6075156 AND 6075255;  -- in your database, not on chain

SELECT event_id, count(*)
FROM my_events
WHERE ledger BETWEEN 6075156 AND 6075255
GROUP BY event_id HAVING count(*) > 1;       -- stored twice
```

If you do not store the RPC's event id, store it from now on: it is unique
per event and lets you deduplicate safely. Until then, compare on
`(ledger, tx_hash)` plus your own per-transaction ordering.

## Step 4: fix the gaps

- **Missing in your database, present in `getEvents`**: re-fetch that range
  from `getEvents` and upsert on the event id.
- **`MISSING_IN_RPC`**: the event exists only in the metadata. Take it from
  the transaction's `resultMetaXdr` (`getTransactions`), or from another RPC
  provider whose `getEvents` has it. Add a note in your database so you know
  where it came from.
- **Duplicates**: add a unique index on the event id.

## Step 5: automate it

Run the check on a schedule and alert on a non-zero exit code. For example,
a GitHub Actions job:

```yaml
on:
  schedule:
    - cron: "17 * * * *"   # hourly
jobs:
  audit:
    runs-on: ubuntu-latest
    steps:
      - uses: dtolnay/rust-toolchain@stable
      - run: cargo install --git https://github.com/Stellar-Event-Integrity-Checker/events-core
      - name: Audit the last ~700 ledgers
        run: |
          LATEST=$(curl -s -X POST "$RPC" -H 'Content-Type: application/json' \
            -d '{"jsonrpc":"2.0","id":1,"method":"getLatestLedger"}' | jq .result.sequence)
          events-core check --rpc "$RPC" --contract "$CONTRACT" \
            --from $((LATEST - 710)) --to $((LATEST - 10)) --format md --output audit.md
        env:
          RPC: https://soroban-testnet.stellar.org
          CONTRACT: CB4AKMZANAGL7VLHPWMEAUC6YYAXJPROMLBHKJNOEAMHUEYRLR2DYKAG
```

Stay a few ledgers behind the latest one so the RPC has finished ingesting
what you check.
