# Proposed architecture

One crate, `diesel-cubrid`, supplies a Diesel `Backend` (`Cubrid`) and a synchronous `CubridConnection`. It depends on Diesel (one pinned minor, third-party backend feature enabled) and on `cubrid-client` from `cubrid-rs`. It does not depend on the async client, the pool crate, Tokio or any other CUBRID Lab project at run time.

## Layers

1. **Dialect and query builder.** A `SqlDialect` selection that disables unsupported features by type (no `RETURNING`; upsert only in the verified form) and a query builder that quotes identifiers and emits one positional placeholder style that the driver path accepts.
2. **Types.** `TypeMetadata` is an enum owned by this crate; `HasSqlType`, `FromSql` and `ToSql` convert between Diesel SQL types and the driver's value representation. Types the driver only carries as strings or bytes are not exposed as typed support until verified.
3. **Bind collection.** A bind collector that stores each bound value with its type metadata, then hands typed values to the driver. If the driver cannot bind, the connection must render values through a single, audited escaping routine; this decision is DIESEL-03 and blocks writes.
4. **Connection.** `establish` parses the URL, `LoadConnection` returns a cursor over the driver's materialized rows, `execute_returning_count` returns affected rows. A connection whose driver session was retired is marked broken and reports it to the pool hook.
5. **Transactions.** A CUBRID-specific `TransactionManager` using savepoint creation and rollback only; nested commit does not emit a release statement.
6. **Errors.** Server error codes captured through the driver map to `DatabaseErrorKind`; unknown codes pass through with the server message.
7. **Optional layers, each behind its own work item.** `R2D2Connection`, migration support through Diesel's migration library, a catalog helper for `table!` declarations, and a later async evaluation.

## Boundaries

The crate never reaches into driver internals. If a needed capability (typed binding, error codes, session reset, last generated key on a session) is missing from the public driver API, the gap is filed against `cubrid-rs` and the dependent item waits. Generated identifiers are only ever read on the same session that ran the insert.

## Version policy

Each diesel-cubrid minor supports one Diesel minor. A Diesel minor upgrade is a planned work item with a compile check, the live CRUD suite and a changelog entry. The Rust floor is the maximum of the pinned dependencies' floors, recorded after a build.

## Decision gate

Record decisions in [the ADR index](adr/README.md). Preserve unknown and unsupported states instead of guessing.
