# Development setup

For planning contributions, clone this repository, read the [requirements](../PRD.md) and [feasibility findings](FEASIBILITY.md), and check relative document links and issue dependencies. No Rust installation or database is required for documentation work.

For future implementation, record the accepted scope first. Use the Rust toolchain that satisfies the highest `rust-version` among the pinned dependencies (Diesel 2.4.1 declares 1.88.0) and record the result of building with exactly that version. Use a disposable CUBRID 11.4 database (for example the `cubrid/cubrid:11.4` container bound to localhost), a dedicated account and uniquely named tables. Never run schema or cleanup statements against a database you do not own. Record the exact server, broker, `cubrid-rs` revision, Diesel version and OS for every live check. Use ephemeral credentials and keep connection strings out of issue logs. See [qualification criteria](SUPPORT_MATRIX.md).
