# tx-engine

A toy payments engine. It reads transactions from a CSV file, applies them to
client accounts, and prints the final account balances as CSV.

```sh
cargo run -- transactions.csv > accounts.csv
```

Accounts go to stdout. Every row that is not applied is reported on stderr as a
warning. The exit code is non-zero only when the input cannot be read or the
output cannot be written.

A row is not applied in two cases, and neither changes any state:

- **Skipped:** the row is malformed and is not a transaction.
- **Refused:** the row is a valid transaction that breaks a rule.

## Testing

```sh
cargo test
```

## Design choices

- **Streaming input.** Rows are read one at a time into a single reused buffer.
  Memory holds only the accounts (at most 65 536) and one small entry per
  deposit, never the whole file.
- **Only deposits are stored.** Only deposits can be disputed, so withdrawals are
  applied and then forgotten.
- **Exact decimals.** `Amount` wraps `rust_decimal::Decimal`. There is no
  floating point. Every addition and subtraction is checked for overflow.
- **Invariants in the types.** The engine cannot be given an invalid
  transaction, even when used as a library:
  - `ClientId(u16)` and `TxId(u32)` are separate types, so they cannot be
    swapped by mistake.
  - Deposits and withdrawals carry a `PositiveAmount`, which can only be built
    from a value above zero.
  - A dispute, resolve or chargeback is `TxKind::Dispute { deposit, action }`.
    It has no amount, and its ID is named for the deposit it refers to.
- **Validation at the edge.** `io` converts each CSV row (`TxRecord`) into a
  `Tx`. The engine never sees raw input.
- **Explicit dispute lifecycle.** Each deposit has a state:
  `Settled → Disputed → Settled` (resolve) or `→ ChargedBack` (final). Each
  `DisputeAction` maps to one state transition and one balance change, in a
  single function.
- **Atomic transactions.** A transaction either applies fully or is refused
  with a `TxError` and changes nothing. Account balances can only be changed
  by the engine, which pairs every release and chargeback with an earlier hold.
- **Bad rows never stop the run.** Only an I/O failure is fatal, and the types
  keep the two apart: the reader yields
  `Result<Result<Tx, RowError>, csv::Error>`. The outer error stops the run. The
  inner one goes to the `on_reject` callback and processing continues.
- **The library does not print.** `run` takes any `Read` and `Write` and a
  callback. The binary chooses to print warnings to stderr.
- **One engine per stream.** `Engine` is plain owned data with no global state.
  A server can run one engine per connection without locks.
- **Errors per module.** Each module keeps its error types in its own
  `error.rs`.
- **No `unsafe`.** The crate forbids `unsafe` and builds cleanly with
  `clippy::pedantic`.

## Assumptions

The specification does not decide these cases.

**Disputes**

- Only deposits can be disputed. A dispute that names a withdrawal is refused.
- A dispute, resolve or chargeback must come from the client who made the
  deposit. Otherwise it is refused.
- A deposit that is already disputed cannot be disputed again until it is
  resolved. A charged-back deposit cannot be disputed again.
- A dispute can make available funds negative if the deposit was already
  withdrawn. The client then owes that amount, and withdrawals keep failing
  while available funds are below the amount requested. A chargeback of that
  deposit leaves the total negative as well.

**Locked accounts**

- A locked account refuses deposits and withdrawals.
- Its disputes can still be opened, resolved and charged back, so held funds
  are never stuck.

**Clients and transaction IDs**

- Only a successful deposit creates a client. A refused transaction never does.
  For example, a withdrawal from an unknown client is refused and the client
  does not appear in the output.
- A deposit that reuses a known deposit ID is refused. Withdrawal IDs are not
  tracked, because the specification guarantees that IDs are unique.

**Input**

- The first row is the header. Columns are matched by name, so their order does
  not matter. Transaction types are lowercase.
- Rows with an unknown type, an invalid client or transaction ID, or text that
  is not valid UTF-8 are skipped.
- A deposit or withdrawal is skipped when its amount is missing, zero or
  negative, or has more than four decimal places. Amounts are never rounded.
  Trailing zeros are allowed (`1.50000` is `1.5`).
- A dispute, resolve or chargeback needs no amount. The column can be empty or
  absent. A number there is ignored, but text that is not a number makes the
  row malformed.
- A transaction that would make a balance overflow is refused.

**Output**

- Amounts are printed without trailing zeros (`1.5`, `2`), which the
  specification allows.
- The header is printed even when there are no accounts.
- Rows are not sorted.
