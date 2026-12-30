# Architecture

One crate, `diesel-cubrid`, supplies a Diesel `Backend` (`Cubrid`) and a synchronous `CubridConnection`. It depends on Diesel (one pinned minor, third-party backend feature enabled) and on `cubrid-client` from `cubrid-rs`. It does not depend on the async client, the pool crate, Tokio or any other CUBRID Lab project at run time.

## Layers

1. **Dialect and query builder.** A `SqlDialect` selection that disables unsupported features by type (no `RETURNING`; no upsert until DIESEL-17 decides) and a query builder that quotes identifiers and emits one positional placeholder style that the driver path accepts.
2. **Types.** `TypeMetadata` is an enum owned by this crate; `HasSqlType`, `FromSql` and `ToSql` convert between Diesel SQL types and the driver's value representation. Types the driver only carries as strings or bytes are not exposed as typed support until verified.
3. **Bind collection.** A bind collector that stores each bound value with its type metadata, then hands typed values to the driver. The driver binds on the server, so this crate has no escaping routine. See [TYPES.md](TYPES.md#how-values-are-bound).
4. **Connection.** `establish` parses the URL, `LoadConnection` returns a cursor over the driver's materialized rows, `execute_returning_count` returns affected rows. A connection whose driver session was retired is marked broken and reports it to the pool hook.
5. **Transactions.** A CUBRID-specific `TransactionManager` using savepoint creation and rollback only; nested commit does not emit a release statement. It uses the driver's autocommit mode, `commit` and `rollback`. The driver's `Transaction` type borrows the client until it ends, while Diesel begins and ends a transaction in separate calls on the same connection.
6. **Errors.** Server error codes captured through the driver map to `DatabaseErrorKind`; unknown codes pass through with the server message.
7. **Optional layers.** `R2D2Connection` behind the `r2d2` feature and migration support through Diesel's migration library exist. There is no catalog helper: [SCHEMA.md](SCHEMA.md) has queries for `table!` declarations. Async support is [deferred](ASYNC.md).

## Boundaries

The crate never reaches into driver internals. If a needed capability (typed binding, error codes, session reset, last generated key on a session) is missing from the public driver API, the gap is filed against `cubrid-rs` and the dependent item waits. Generated identifiers are only ever read on the same session that ran the insert.

## Version policy

Each diesel-cubrid minor supports one Diesel minor. A Diesel minor upgrade is a planned work item with a compile check, the live CRUD suite and a changelog entry. The Rust floor is the maximum of the pinned dependencies' floors, recorded after a build.

## Decision gate

Record decisions in [the ADR index](adr/README.md). Preserve unknown and unsupported states instead of guessing.
