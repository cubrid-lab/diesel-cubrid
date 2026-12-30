# Async support

Assessment for #14, written on 2026-12-29 from the source of `diesel-async` 0.10.1, cubrid-rs revision `0e490ac` (the one that `Cargo.toml` pins) and this crate. Nothing on this page was run against a server, and the repository contains no async code.

## Decision: deferred

Decided on 2026-12-30 by the maintainer (@yeongseon) in [#21](https://github.com/cubrid-lab/diesel-cubrid/pull/21).

No driver defect blocks an async connection any more. It should still wait, for these reasons:

- The synchronous crate has no release yet. The driver crates are not on crates.io, and the async driver, `cubrid-tokio`, would be one more that has to be published first.
- `diesel-async` 0.x is a second interface that can change in every minor. Each one works with one Diesel minor (0.10.1 requires `diesel ~2.4.0`), so every upgrade would wait for both.
- The gain is small today. `cubrid-tokio` reads the whole result before it returns, like the synchronous client, so a stream of rows would save no memory. An async connection would save threads, not work.
- No user has asked for it in this repository yet.

Until then, an async program can run a `CubridConnection`, or a pool of them, inside `tokio::task::spawn_blocking`.

## Driver status

"State" describes the pinned revision `0e490ac`. A later revision can differ.

| Item | State | What it means here |
|---|---|---|
| [cubrid-rs#62](https://github.com/cubrid-lab/cubrid-rs/issues/62), a session after an interrupted request | Closed, fix is in `0e490ac` | A request marks the connection as broken before it sends anything and clears the mark after the last byte of the answer. A future that is dropped in between leaves a closed connection, never one with an old answer waiting in it. |
| [cubrid-rs#60](https://github.com/cubrid-lab/cubrid-rs/issues/60), capacity of the async pool | Closed, fix is in `0e490ac` | Matters only to users of the `cubrid-pool` crate. A Diesel connection would use the pools of `diesel-async`. |
| [cubrid-rs#74](https://github.com/cubrid-lab/cubrid-rs/issues/74), deadlines | Closed, fix is in `0e490ac` | `timeout` in the URL limits each request in the same way as in the synchronous client. |
| [cubrid-rs#98](https://github.com/cubrid-lab/cubrid-rs/issues/98), transactions and statements that borrow the connection | Not in `0e490ac` | Not needed, also when a later revision has them. Diesel's transaction manager tracks the transaction itself. |
| Cancelling a statement on the server | `cubrid-tokio` has no function for it | A dropped future ends the client's side only. The server may go on with the statement, and the outcome of a write or a `COMMIT` is unknown. |
| Publication | None of the `cubrid-rs` crates is on crates.io (checked 2026-12-29) | Blocks a release, not the development. |

## Two ways to build it

### Wrap the synchronous connection

`diesel-async` has [`SyncConnectionWrapper`](https://github.com/diesel-rs/diesel/blob/v2.4.1/diesel_async/src/sync_connection_wrapper/mod.rs), which runs a synchronous connection on Tokio's threads for blocking work. A type check outside this repository showed:

- `SyncConnectionWrapper<CubridConnection>` is not an `AsyncConnection` today. One trait is missing: `diesel::connection::WithMetadataLookup`.
- With that trait added to a copy of this crate, the type check passes. The bind collector, the rows and the transaction manager already meet the other conditions.

So the code is a few lines. The behavior is the open part:

- The documentation of the wrapper says that only SQLite is supported.
- A dropped future does not stop the blocking call. The call keeps the connection until the server answers or `timeout` ends it.
- The wrapper reads the transaction state through `exclusive_connection`, which panics while such a call still runs. A pool reads that state to decide whether it can use the connection again, so a cancelled request on a pooled connection could panic there. This follows from the source and has to be tested before anyone relies on it.

### Write a connection on `cubrid-tokio`

[`AsyncConnection`](https://github.com/diesel-rs/diesel/blob/v2.4.1/diesel_async/src/lib.rs) asks for much less than the synchronous side did, because `Cubrid`, the query builder, the types, the bind collector and the rows can be used as they are. New code would be:

- `SimpleAsyncConnection`, `AsyncConnectionCore`, `AsyncConnection` and `PoolableConnection`. `cubrid_tokio::Client` is `Send`, which they need.
- An own transaction manager. [`AnsiTransactionManager`](https://github.com/diesel-rs/diesel/blob/v2.4.1/diesel_async/src/transaction_manager.rs) sends `BEGIN` and `RELEASE SAVEPOINT`, and CUBRID rejects both (`begin` and `savepoint-release` in [DIALECT_EVIDENCE.md](DIALECT_EVIDENCE.md)). It has to follow the rules of `src/transaction.rs` for a deadlock and for a `COMMIT` without an answer.
- Error mapping for `cubrid_tokio::Error`, which is another type than the error of the synchronous client.

What cancellation does, and what such a connection must keep true:

| Future dropped | Connection afterwards | Required behavior |
|---|---|---|
| During a request | The driver has marked it as broken | Every later call fails, and a pool discards it. No statement is repeated. |
| During `COMMIT` or `ROLLBACK` | The same | The outcome is reported as unknown, never as success. |
| In a transaction, while the program waits for something else | Healthy, with an open transaction and its locks | `diesel-async` documents this as a dangling transaction. The pool must discard the connection, and the next statement must not commit the abandoned work. |

## When to take it up again

All of these:

1. The synchronous crate has been published (#15).
2. A user describes a program for which blocking threads are the problem.
3. `diesel-async` supports the Diesel minor that this crate supports at that time.

Start with the wrapper, because it adds the least code. Accept it only when live tests cover a cancelled statement, a cancelled `COMMIT` and a cancelled request on a pooled connection. If one of them cannot be made safe, write the connection on `cubrid-tokio`, behind a feature or in its own crate, with the same tests.
