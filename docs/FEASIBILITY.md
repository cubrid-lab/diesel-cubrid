# Feasibility findings

> This is the record from before the first implementation. For verified results see [SUPPORT_MATRIX.md](SUPPORT_MATRIX.md) and the pages it links. Two statements below no longer hold: `cubrid-client` binds parameters on the server since cubrid-rs revision `5841c5e` or earlier, and the pool, statement and cancellation defects listed there are closed.

Recorded 2026-12-10 from reading Diesel 2.4.1 (tag `v2.4.1`, commit `2010fbd64a768bab9fb01882c35f59e5abc1d855`) and from manual statements run in `csql` on CUBRID 11.4.6 (build 11.4.6.1963-0e7d3c1, `cubrid/cubrid:11.4`, disposable database). These are planning observations, not driver evidence: no Diesel code, `cubrid-rs` call or CUBRID connection from this repository has run. Each row names the work item that must turn it into a verified result.

## Diesel extension contract

| Finding | Source | Consequence |
|---|---|---|
| A third-party backend needs the `i-implement-a-third-party-backend-and-opt-into-breaking-changes` feature. Diesel reserves the right to break those APIs in any minor release and advises publishing crates to restrict the supported Diesel version to the current minor. | `diesel/src/lib.rs` feature documentation | Support exactly one Diesel minor per diesel-cubrid minor. Pin `diesel = "~2.4"`; each Diesel minor is a planned compatibility task (DIESEL-01, DIESEL-15). |
| `Connection` is sealed behind the same feature. A backend implements `Backend` (query builder, `RawValue`, `BindCollector`), `SqlDialect` (about 20 associated types), `TypeMetadata`, `HasSqlType` for ten base SQL types, then `Connection`, `SimpleConnection`, `LoadConnection`, a `TransactionManager`, row and field types. | `backend.rs`, `connection/mod.rs` | The surface is large but enumerable. DIESEL-01 proves it with a compile-only skeleton before any behavior is written. |
| `SqlDialect` lets a backend select returning, upsert, default-keyword, batch-insert, alias, concat and window-frame behavior per backend. A backend without `RETURNING` selects `DoesNotSupportReturningClause`, which removes `get_result`/`returning` for it at compile time. | `backend.rs`, bundled backends | Unsupported CUBRID features can be rejected by the type system rather than at run time. |
| `diesel_cli` is built with a fixed set of backend features; it has no plug-in point for a third-party backend. | `diesel_cli/Cargo.toml` | `print_schema` and `diesel migration run` cannot target CUBRID. Plan hand-written `table!` declarations first and a library-level migration runner (DIESEL-12, DIESEL-13). |
| `diesel_migrations` is generic over `Connection + MigrationConnection`, which requires a `setup` method creating the version table. | `diesel/src/migration/mod.rs` | Library-level migration support is plausible once a connection exists. Whether embedded migrations work with the backend's derive macros is unverified. |
| Pooling: `diesel::r2d2::ConnectionManager<T>` requires `R2D2Connection` (`ping`, `is_broken`). | `diesel/src/r2d2.rs` | A pooled `CubridConnection` is a small addition once the connection exists (DIESEL-11), subject to session-reset guarantees in `cubrid-rs`. |
| `diesel` 2.4.1 declares `rust-version = 1.88.0`. | crates.io metadata | diesel-cubrid's MSRV is at least 1.88, higher than the Rust floor declared by the workspace of `cubrid-rs`. Record the combined minimum by building, not by arithmetic (DIESEL-15). |

## CUBRID SQL observations (11.4.6, `csql`)

| Statement | Result | Dialect consequence |
|---|---|---|
| `INSERT … RETURNING id`, `UPDATE … RETURNING n` | Syntax error | No `RETURNING`. Generated keys need another mechanism. |
| `SELECT LAST_INSERT_ID()` after an insert | Returns the generated key | Candidate for generated-id retrieval (DIESEL-09). Session scope, multi-row and failure behavior are unverified. |
| `INSERT … ON DUPLICATE KEY UPDATE n = n + 10` | Accepted | Upsert exists in a form distinct from `ON CONFLICT`. |
| `INSERT … ON DUPLICATE KEY UPDATE n = VALUES(n)` | Syntax error | The row-reference function is not available. Diesel's upsert expressions need a CUBRID-specific rendering or must be rejected (DIESEL-17). |
| `INSERT … ON CONFLICT DO NOTHING` | Syntax error | No `ON CONFLICT`. |
| `'x' \|\| 'y'` | `'xy'` | Concatenation operator works in the default server mode. Mode dependence is unverified. |
| `"name"` and `` `name` `` identifiers | Both accepted | Identifier quoting choice must be fixed and tested with reserved words and embedded quotes (DIESEL-04). |
| `LIMIT 1, 1` | Accepted (offset, count) | `LIMIT … OFFSET …` form must be checked as the generated form. |
| `CAST(1 AS BOOLEAN)` | Error "invalid use of cast" | No boolean column type to rely on. Mapping Diesel `Bool` is a design decision (DIESEL-05). |
| `SAVEPOINT s`, `ROLLBACK TO SAVEPOINT s` (autocommit off) | Work, including nesting; rollback to the outer name discards inner work | Savepoint rollback is available. |
| `RELEASE SAVEPOINT s` | Syntax error | Diesel's default transaction manager emits a release on nested commit. A CUBRID-specific `TransactionManager` is required (DIESEL-07). |
| `CREATE TABLE` then `ROLLBACK` (autocommit off) | The table is not present afterwards | DDL appeared transactional in this session. Migration atomicity needs a dedicated test (DIESEL-13). |
| Unique-key violation | Server error with a descriptive message | The numeric code and any SQLSTATE-like value must be captured through the driver to map `DatabaseErrorKind` (DIESEL-08). |

## cubrid-rs readiness

| Fact | Consequence |
|---|---|
| `cubrid-client`, `cubrid-protocol`, `cubrid-tokio` and `cubrid-pool` are not published on crates.io (checked 2026-12-10). | diesel-cubrid cannot be published until its dependencies are; development may pin a git revision. Tracked in [cubrid-rs#37](https://github.com/cubrid-lab/cubrid-rs/issues/37). |
| The synchronous client returns fully materialized rows (`QueryResult`) and its `Value` type has no dedicated numeric, timezone-aware, JSON or collection variant. | A row cursor over materialized rows is straightforward. Fidelity for those types must be audited, not assumed (DIESEL-18). |
| Parameters in direct queries are interpolated into SQL text on the client. Typed binding is tracked in [cubrid-rs#73](https://github.com/cubrid-lab/cubrid-rs/issues/73). | Diesel promises bound parameters. Until binding is verified, every bound type needs an adversarial escaping test set, or write support waits (DIESEL-03). |
| Pool session isolation, statement ownership and async cancellation are open driver defects ([#61](https://github.com/cubrid-lab/cubrid-rs/issues/61), [#63](https://github.com/cubrid-lab/cubrid-rs/issues/63), [#62](https://github.com/cubrid-lab/cubrid-rs/issues/62)). | Pooled and async support depend on their resolution. |

## Verdict

A synchronous backend is feasible in principle, and the core contract can be validated without waiting for the driver release. The three gating risks are (1) the unstable Diesel extension API, (2) the bind-parameter path, and (3) behaviors that differ from Diesel defaults (no `RETURNING`, no savepoint release, different upsert). The roadmap therefore starts with evidence work, then the backend and connection, then conformance, then optional features.
