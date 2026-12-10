# diesel-cubrid

**Planned · Pre-development · CUBRID Lab**

A Rust developer who uses [Diesel](https://diesel.rs) should be able to keep Diesel's query DSL, derives and migration workflow and point them at a CUBRID database. This repository plans a Diesel backend and synchronous connection built on [`cubrid-rs`](https://github.com/cubrid-lab/cubrid-rs). It is not an ORM framework and does not replace Diesel's API.

## Status

There is no crate, no installable package and no verified support target yet. Nothing here executes against CUBRID. The planning documents record what must be proven first, because Diesel's backend extension API is explicitly outside its stability guarantees and the underlying driver is not yet on crates.io.

## Intended experience (design target, not available)

An application declares tables with Diesel's `table!`, derives `Queryable` and `Insertable`, opens a `CubridConnection` with a CUBRID URL, and runs `insert_into`, `select`, `update`, `delete` and `transaction` as documented by Diesel. Where CUBRID cannot support a Diesel feature (for example `RETURNING`), the feature must fail at compile time or return a clear error, never emit SQL that the server rejects at run time.

[Requirements](PRD.md) · [Feasibility findings](docs/FEASIBILITY.md) · [Architecture](docs/ARCHITECTURE.md) · [Development sequence](ROADMAP.md) · [Compatibility](docs/SUPPORT_MATRIX.md) · [Contribute](CONTRIBUTING.md) · [MIT license](LICENSE)
