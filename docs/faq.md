# FAQ

### Does a clean report prove my contract's events are all correct?

It proves that, for that contract and ledger range, `getEvents` returned
exactly the events recorded in the transaction metadata the same RPC served.
Both sources come from one RPC server, so if that server's stored metadata
were itself incomplete (as in the 2025 archival incident, where events were
left out of ledger metadata), both would agree and the report would be
clean. To guard against that, run the check against a second provider, see
[RPC providers](rpc-providers.md).

### Why can't I check last month's ledgers?

RPC servers keep a rolling window of recent ledgers, by default 120960
ledgers (about 7 days). Older ranges are refused with
`OUT_OF_RETENTION` (API) or "outside this RPC's history" (CLI). Use a
provider with longer retention for `getEvents` and `getTransactions`.

### Why is a range limited to 5000 ledgers in the API?

Checking a ledger means downloading and decoding every transaction in it,
not only your contract's: on testnet that is often 20 or more per ledger.
5000 ledgers can mean 100,000 transactions. The limit keeps one request from
tying up the service and the RPC provider. The CLI has no limit; for long
ranges, use it or split the range.

### Why does it download every transaction, not just mine?

Two reasons. `getTransactions` cannot filter by contract. And the event ids
of transaction-level events (like the XLM `fee` events) are counted across
the whole ledger, so computing them needs every transaction in order. See
[How reconciliation works](how-reconciliation-works.md).

### Which events are compared?

Events of type `contract` emitted by the contract you name: both
operation-level events and, since Protocol 23, transaction-level events
(fees and refunds emitted by the native XLM token, for example). System and
diagnostic events are not compared, because `getEvents` with a contract
filter does not return them.

### What about failed transactions?

Their metadata is decoded too. A failed transaction's operation events are
rolled back, so it normally only has transaction-level events (it still paid
a fee), which the RPC also returns.

### What does `event_index` mean?

It is the number after the hyphen in the RPC's event id. For an event
emitted by an operation it is the event's position among that operation's
events (0 = first). For transaction-level events it is a counter for that
stage, as described in
[How reconciliation works](how-reconciliation-works.md). Two events in the
same transaction can share an `event_index` (say, from different
operations), so always use the full `event_id` to identify an event.

### I got `MISSING_IN_META`. Is the RPC lying?

Probably not. More likely the event is of a kind whose id rule the tool does
not know yet, for example after a protocol upgrade. Please open an issue on
[events-core](https://github.com/Stellar-Event-Integrity-Checker/events-core/issues)
with the JSON report.

### Does it work on mainnet?

Yes. The tool is network-agnostic: give it a mainnet RPC URL and a mainnet
contract ID. The hosted API only accepts RPC hosts on its allowlist, which by
default includes public mainnet providers.

### Is my data sent anywhere?

The CLI and library only talk to the RPC URL you give them. The API receives
your request (RPC URL, contract ID, range), calls that RPC and returns the
report; it stores nothing.

### How is this different from SDF's remediation guide?

[Reconciling Stellar Events](https://stellar.org/blog/developers/reconciling-stellar-events)
tells operators of each data source (Galexie, Horizon, RPC, Hubble) how to
repair the 2025 gap. This project is a general tool to *detect* gaps for a
given contract and range, on any network, at any time.
