# Diesel backend contract

What Diesel 2.4.1 requires from a backend, and where this crate provides it. Built with Rust 1.88.0, the version that Diesel 2.4.1 declares, and with stable.

The feature `i-implement-a-third-party-backend-and-opt-into-breaking-changes` makes these items public. Diesel may change them in any minor release. Links go to the tag [`v2.4.1`](https://github.com/diesel-rs/diesel/tree/v2.4.1/diesel/src).

## Required items

| Diesel source | Trait | Provides | In this crate |
|---|---|---|---|
| [`backend.rs`](https://github.com/diesel-rs/diesel/blob/v2.4.1/diesel/src/backend.rs) | `Backend` | `QueryBuilder`, `RawValue`, `BindCollector` | `src/backend.rs` |
| `backend.rs` | `SqlDialect` | 17 associated types, listed with their evidence in [DIALECT_EVIDENCE.md](DIALECT_EVIDENCE.md) | `src/backend.rs` |
| `backend.rs` | `TrustedBackend`, `DieselReserveSpecialization` | marker traits, public only with the feature | `src/backend.rs` |
| [`sql_types/mod.rs`](https://github.com/diesel-rs/diesel/blob/v2.4.1/diesel/src/sql_types/mod.rs) | `TypeMetadata` | `TypeMetadata`, `MetadataLookup` | `src/backend.rs` |
| `sql_types/mod.rs` | `HasSqlType<ST>` | `BigInt`, `Binary`, `Date`, `Double`, `Float`, `Integer`, `SmallInt`, `Text`, `Time`, `Timestamp` are required by `Backend`; `Bool` is added | `src/backend.rs` |
| [`query_builder/mod.rs`](https://github.com/diesel-rs/diesel/blob/v2.4.1/diesel/src/query_builder/mod.rs) | `QueryBuilder` | `push_sql`, `push_identifier`, `push_bind_param`, `finish` | `src/query_builder.rs` |
| `query_builder/mod.rs` | `QueryFragment` | `LimitOffsetClause`, its two boxed forms, `Concat`, `Exists`, `ParenthesisWrapper` | `src/query_builder.rs` |
| `query_builder/mod.rs` | `IntoBoxedClause`, `IntoBoxedCloneClause` | boxed limit and offset | `src/query_builder.rs` |
| `query_builder/combination_clause.rs` | `SupportsCombinationClause` | marker for each of `UNION`, `EXCEPT`, `INTERSECT` | `src/query_builder.rs` |
| [`query_builder/bind_collector.rs`](https://github.com/diesel-rs/diesel/blob/v2.4.1/diesel/src/query_builder/bind_collector.rs) | `BindCollector`, `MoveableBindCollector`, `BindData` | typed values in statement order | `src/value.rs` |
| `serialize.rs`, `deserialize.rs` | `ToSql`, `FromSql`, `FromSqlRef` | one pair for each type | `src/types.rs` |
| [`row.rs`](https://github.com/diesel-rs/diesel/blob/v2.4.1/diesel/src/row.rs) | `Row`, `RowSealed`, `RowIndex`, `Field`, `IntoOwnedRow` | access to a loaded row | `src/row.rs` |
| [`connection/mod.rs`](https://github.com/diesel-rs/diesel/blob/v2.4.1/diesel/src/connection/mod.rs) | `SimpleConnection`, `Connection`, `ConnectionSealed`, `LoadConnection` | connect, batch, count, load | `src/connection.rs` |
| [`connection/transaction_manager.rs`](https://github.com/diesel-rs/diesel/blob/v2.4.1/diesel/src/connection/transaction_manager.rs) | `TransactionManager` | begin, commit, roll back, status | `src/transaction.rs` |
| `result.rs` | `DatabaseErrorInformation` | message and names | `src/error.rs` |
| `migration/mod.rs` | `MigrationConnection` | version table | `src/connection.rs` |
| [`r2d2.rs`](https://github.com/diesel-rs/diesel/blob/v2.4.1/diesel/src/r2d2.rs) | `R2D2Connection` | `ping`, `is_broken` | `src/connection.rs` |

Not exported to third-party backends in 2.4.1: the types of locking clauses. See the gaps in [DIALECT_EVIDENCE.md](DIALECT_EVIDENCE.md#gaps).

## Upgrade to a new Diesel minor

One minor of this crate supports one minor of Diesel. An upgrade is one work item and one pull request.

1. Read Diesel's changelog and migration guide for changes to the items above.
2. Change `diesel` and `diesel_migrations` in `Cargo.toml` to `~2.N.P` and run `cargo check --all-features --all-targets`.
3. For each new associated type of `SqlDialect`, add cases to `probes/dialect/cases.txt`, run them, and record the choice in DIALECT_EVIDENCE.md.
4. Compare `connection/transaction_manager.rs` of both versions. The status rules for broken and rolled back connections must still match `src/transaction.rs`.
5. Try each gap again. Diesel may have made one of them avoidable.
6. Build with exactly the Rust version that the new Diesel declares, and with the minor before it. If the minimum changed, change it in `rust-version`, in `.github/workflows/ci.yml` and in the documents that `git grep '1\.88'` finds. Try to build a project with the `r2d2` feature without the `cargo update` line of `scripts/check_consumer.sh`. If it builds, remove the line and the workaround in SUPPORT_MATRIX.md.
7. Run the offline tests, the doc tests, `scripts/check_consumer.sh` and the live tests on every server in [SUPPORT_MATRIX.md](SUPPORT_MATRIX.md).
8. Change the Diesel version in README.md, GETTING_STARTED.md and SUPPORT_MATRIX.md, and update this file with its links.
9. The next release of this crate gets a new minor version. Its release note names the last version that works with the old Diesel minor.

A Diesel patch release needs no change here: `~2.4.1` allows it, and new projects get it at once. `Cargo.lock` keeps CI on the old one, except for the clean consumer and the first-use guide, which have no lock file. To test a patch everywhere, run `cargo update diesel diesel_derives diesel_migrations` in a pull request.
