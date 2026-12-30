# Development setup

Documentation work needs neither Rust nor a database. Check relative links.

## Offline checks

Use Rust 1.88.0, the version in `Cargo.toml`, and stable.

```bash
cargo fmt --check
cargo clippy --all-features --all-targets -- -D warnings
cargo test --all-features
```

The live tests show up as `ignored` here. That is not a pass.

## Clean consumer

CI also builds and runs two new projects outside the repository, one without features and one with all of them. They use the declared Rust version, a new `Cargo.lock` and only the files that would be in the package. No database is needed:

```bash
rustup run --install 1.88 scripts/check_consumer.sh
```

## Live tests

Use a disposable database that you own:

```bash
docker run -d --name diesel-cubrid-test -e CUBRID_DB=testdb -p 127.0.0.1:33000:33000 cubrid/cubrid:11.4
CUBRID_TEST_URL=cubrid://dba:@127.0.0.1:33000/testdb cargo test --all-features --test live -- --ignored
```

Each test creates its own tables, whose names start with `dc_`, and drops them, also when it fails. A test never drops a table that it did not create: if a name is taken, it fails. The migration test also creates and drops `__diesel_schema_migrations`, and the test of `CALL` the user `dc_tx_call`.

For every live result, record the server build, the `cubrid-rs` revision, the Diesel version, the Rust version and the OS. Keep connection strings out of issues and logs. See [SUPPORT_MATRIX.md](SUPPORT_MATRIX.md).

The schema tests also create and drop users whose names start with `dc_`, so the user in the URL has to be `dba`.

## First-use guide

CI runs the commands and the program in [GETTING_STARTED.md](GETTING_STARTED.md) against the checked-out code. To run them against `main` on your machine, with port 33000 free:

```bash
scripts/run_guide.sh docs/GETTING_STARTED.md
```
