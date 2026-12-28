# Compatibility

Status: pre-release. Released packages: none. Only combinations that were executed are listed.

## Verified on 2026-12-28

| Dimension | Verified |
|---|---|
| Diesel | 2.4.1 |
| CUBRID server and broker | 11.4.7.1995 and 11.2.9.0866 (`cubrid/cubrid` containers, default parameters, `READ COMMITTED`) |
| Driver | `cubrid-client` from cubrid-rs revision `5841c5e` |
| Rust | 1.88.0 and stable |
| OS | Linux x86-64 |

Other server versions are not supported yet. The dialect probe also ran on 11.0.17 and 10.2.19, but the test suite did not.

| Capability | State | Evidence |
|---|---|---|
| Backend and dialect | Works | [DIALECT_EVIDENCE.md](DIALECT_EVIDENCE.md), [BACKEND_CONTRACT.md](BACKEND_CONTRACT.md) |
| Queries: filters, joins, aliases, aggregates, `EXISTS`, `UNION` and similar, boxed queries, `LIMIT`, `OFFSET` | Works | `tests/live/crud.rs` |
| Insert of one or many rows, insert from select, update, delete | Works | `tests/live/crud.rs` |
| Types | Works for the listed types | [TYPES.md](TYPES.md), `tests/live/types.rs` |
| Transactions and savepoints | Works | `tests/live/transactions.rs` |
| Errors | Works | [ERROR_CODES.md](ERROR_CODES.md), `tests/live/errors.rs` |
| Generated keys | Works through `last_insert_id` | [GENERATED_KEYS.md](GENERATED_KEYS.md), `tests/live/keys.rs` |
| Pool, feature `r2d2` | Works | `tests/live/pool.rs` |
| Migrations with `diesel_migrations` | Works | `tests/live/migrations.rs` |
| TLS, feature `tls` | Builds, not run | none |
| `RETURNING`, `on_conflict`, batch update, `for_update()` | Compile error | doc tests, [DIALECT_EVIDENCE.md](DIALECT_EVIDENCE.md) |
| Window frames, `not(..)` in a select list, a filter without a table | Not supported; compile, but the server reports a syntax error | [DIALECT_EVIDENCE.md](DIALECT_EVIDENCE.md#gaps) |
| `diesel` command-line tool | Not supported; it has no extension point for other backends | [FEASIBILITY.md](FEASIBILITY.md) |
| Schema helper, async, upsert | Not started | #12, #14, #17 |

## Transactions

A nested transaction is a savepoint. CUBRID has no `RELEASE SAVEPOINT`, so finishing a nested transaction sends nothing and its work belongs to the outer one.

When `COMMIT` or `ROLLBACK` fails, the outcome is unknown and the connection refuses all further calls.

## Migrations

`diesel_migrations` works with embedded and file-based migrations. On both servers `CREATE TABLE` belongs to the transaction, so a migration that fails halfway leaves nothing behind and is not recorded. Several statements in one `up.sql` are supported.

## Rust 1.88 with `r2d2`

`scheduled-thread-pool` 0.2.8, a dependency of `r2d2`, needs a newer Rust than 1.88 but does not declare it. On Rust 1.88 run this once:

```bash
cargo update scheduled-thread-pool --precise 0.2.7
```

## Versions

During 0.x, a breaking change needs a new minor and a compatible fix a new patch. Record every increase of the Rust version, every change of the Diesel minor and the last compatible version. Publishing to crates.io needs published `cubrid-rs` crates and a build by an outside project with the declared Rust version.
