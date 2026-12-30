# diesel-cubrid

**Pre-release · CUBRID Lab**

A Rust developer who uses [Diesel](https://diesel.rs) can keep Diesel's query DSL, derives and migration workflow and point them at a CUBRID database. This repository contains a Diesel backend and a synchronous connection built on [`cubrid-rs`](https://github.com/cubrid-lab/cubrid-rs). It is not an ORM framework and does not replace Diesel's API.

## Status

The backend, the connection, transactions, a pool and migrations work against CUBRID 11.4 and 11.2. There is no release yet: the crate [cannot be published](docs/RELEASING.md) before the `cubrid-rs` crates are. [Compatibility](docs/SUPPORT_MATRIX.md) lists what was run and what is not supported.

## Example

[First use](docs/GETTING_STARTED.md) goes from an empty directory to a running program, with a disposable server. In short:

```toml
[dependencies]
diesel = { version = "~2.4.1", default-features = false }
diesel-cubrid = { git = "https://github.com/cubrid-lab/diesel-cubrid" }
```

```rust
use diesel::prelude::*;
use diesel_cubrid::CubridConnection;

diesel::table! {
    users (id) {
        id -> Integer,
        name -> Text,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut conn = CubridConnection::establish("cubrid://dba:@127.0.0.1:33000/testdb")?;
    diesel::insert_into(users::table).values(users::name.eq("Ada")).execute(&mut conn)?;
    let id = conn.last_insert_id()?;
    let names: Vec<String> = users::table.select(users::name).load(&mut conn)?;
    println!("{id:?} {names:?}");
    Ok(())
}
```

CUBRID has no `RETURNING`, so `returning` and `get_result` on an insert do not compile. Read [generated keys](docs/GENERATED_KEYS.md) with `last_insert_id` instead.

| Feature | Adds |
|---|---|
| `chrono` | `DATE`, `TIME`, `DATETIME` and `TIMESTAMP` columns |
| `r2d2` | connection pools through `diesel::r2d2` |
| `tls` | TLS to brokers that run with `SSL=ON` |

[Requirements](PRD.md) · [Feasibility findings](docs/FEASIBILITY.md) · [Architecture](docs/ARCHITECTURE.md) · [Development sequence](ROADMAP.md) · [Declaring tables](docs/SCHEMA.md) · [Types](docs/TYPES.md) · [Errors](docs/ERROR_CODES.md) · [Contribute](CONTRIBUTING.md) · [MIT license](LICENSE)
