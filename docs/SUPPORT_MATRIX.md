# Compatibility

Status: pre-release. Released packages: none. Only combinations that were executed are listed.

## Verified on 2026-12-29

| Dimension | Verified |
|---|---|
| Diesel | 2.4.1 |
| CUBRID server and broker | 11.4.7.1995 and 11.2.9.0866 (`cubrid/cubrid` containers, default parameters, `READ COMMITTED`) |
| Driver | `cubrid-client` from cubrid-rs revision `d9c6685` |
| Rust | 1.88.0 and stable |
| OS | Linux x86-64 |

Other server versions are not supported yet. The live tests also passed on 11.0.17.0452 and 10.2.19.9052 with cubrid-rs revision `0e490ac`, but CI does not run them there.

| Capability | State | Evidence |
|---|---|---|
| Backend and dialect | Works | [DIALECT_EVIDENCE.md](DIALECT_EVIDENCE.md), [BACKEND_CONTRACT.md](BACKEND_CONTRACT.md) |
| Queries: filters, joins, aliases, aggregates, `EXISTS`, `UNION` and similar, boxed queries, `LIMIT`, `OFFSET` | Works, except the aggregates in the next row | `tests/live/crud.rs` |
| Aggregate over an expression with a bound value, such as `sum(n + 1)`, grouped by an indexed column | **Wrong result without an error**: `NULL` or 0. The cause is in the server. Give the value a type. | [TYPES.md](TYPES.md#expressions-with-bound-values), `tests/live/crud.rs` |
| Insert of one or many rows, insert from select, update, delete | Works | `tests/live/crud.rs` |
| Types | Works for the listed types. `sum` of `SMALLINT` and `INT` overflows in the type of the column. | [TYPES.md](TYPES.md), `tests/live/types.rs` |
| Transactions and savepoints | Works | `tests/live/transactions.rs` |
| `CALL` and `EVALUATE`, sent with `sql_query` or `batch_execute` | Works. Outside a transaction, the work of a `CALL` is committed. | `tests/live/transactions.rs` |
| Errors | Works | [ERROR_CODES.md](ERROR_CODES.md), `tests/live/errors.rs` |
| Generated keys | Works through `last_insert_id` | [GENERATED_KEYS.md](GENERATED_KEYS.md), `tests/live/keys.rs` |
| Pool, feature `r2d2` | Works | `tests/live/pool.rs` |
| Migrations with `diesel_migrations` | Works | `tests/live/migrations.rs` |
| TLS, feature `tls` | Builds, not run | none |
| `RETURNING`, `on_conflict`, batch update, `for_update()` | Compile error | doc tests, [DIALECT_EVIDENCE.md](DIALECT_EVIDENCE.md) |
| Window frames, `not(..)` in a select list, a filter without a table | Not supported; compile, but the server reports a syntax error | [DIALECT_EVIDENCE.md](DIALECT_EVIDENCE.md#gaps) |
| `Bool` column or value as a condition, such as `filter(flag)` | Not supported; compiles, but 11.2 and 11.4 report a syntax error. Write `filter(flag.eq(true))`. | [TYPES.md](TYPES.md#differences-to-know), `tests/live/crud.rs` |
| `case_when` with a bound number as a branch | Not supported; compiles, but the result cannot be read | [TYPES.md](TYPES.md#expressions-with-bound-values), `tests/live/types.rs` |
| `diesel` command-line tool | Not supported; it has no extension point for other backends | [FEASIBILITY.md](FEASIBILITY.md) |
| Async | Not supported; deferred | [ASYNC.md](ASYNC.md) |
| Upsert | Diesel's functions are a compile error. CUBRID's own statements work through `sql_query`. | [UPSERT.md](UPSERT.md), `tests/live/upsert.rs` |
| `table!` declarations | Written by hand. Two catalog queries print the columns and the key, and name the columns without a mapping. | [SCHEMA.md](SCHEMA.md), `tests/live/schema.rs` |

## Transactions

A nested transaction is a savepoint. CUBRID has no `RELEASE SAVEPOINT`, so finishing a nested transaction sends nothing and its work belongs to the outer one.

When `COMMIT` or `ROLLBACK` fails, the outcome is unknown and the connection refuses all further calls.

## Migrations

`diesel_migrations` works with embedded and file-based migrations. On both servers `CREATE TABLE` belongs to the transaction, so a migration that fails halfway leaves nothing behind and is not recorded. Several statements in one `up.sql` are supported.

## Rust version

The minimum is 1.88, the version that Diesel 2.4.1 declares. The `cubrid-rs` crates declare 1.85.

| Rust | Result on Linux x86-64 |
|---|---|
| 1.87.0 | Cargo refuses to build. With `--ignore-rust-version` it fails in `dsl_auto_type`, a dependency of Diesel that uses syntax from 1.88. |
| 1.88.0 | CI runs the offline tests, a [clean consumer](DEVELOPMENT_SETUP.md#clean-consumer) with and without all features, and the [first-use guide](GETTING_STARTED.md) against CUBRID 11.4. |
| stable | CI runs the offline and the live tests. |

## Rust 1.88 with `r2d2`

`scheduled-thread-pool` 0.2.8, a dependency of `r2d2`, needs `parking_lot` 0.13 and with it Rust 1.95, but does not declare it. On Rust 1.88 run this once:

```bash
cargo update scheduled-thread-pool --precise 0.2.7
```

## Versions

During 0.x, a breaking change needs a new minor and a compatible fix a new patch. Record every increase of the Rust version, every change of the Diesel minor and the last compatible version. [Releasing](RELEASING.md) lists what has to be true before a version is published.
