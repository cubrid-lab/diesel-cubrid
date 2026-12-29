# First use

From an empty directory to a program that reads and writes a CUBRID table with Diesel. You need Rust 1.88 or later, Git and Docker. CI runs the commands and the program on this page as they are written, against CUBRID 11.4.

## Limits to know first

- **No release:** the crate is not on crates.io. Cargo takes it from the `main` branch, which can change without notice. `Cargo.lock` keeps the revision that you started with.
- **One Diesel minor:** it works with Diesel 2.4 only.
- **No `RETURNING`:** `returning(..)` and `get_result(..)` on an insert, update or delete do not compile. Read a new key with `last_insert_id()`.
- **No upsert in the query builder:** `on_conflict(..)`, `replace_into(..)` and `insert_or_ignore_into(..)` do not compile. CUBRID has its own form, `INSERT .. ON DUPLICATE KEY UPDATE`, which you can send with `diesel::sql_query`.
- **No `diesel` command-line tool:** it cannot connect to CUBRID, so you write the `table!` declarations yourself. [Two queries](SCHEMA.md) help with that. Migrations run from your program with `diesel_migrations`.
- **Types:** `NUMERIC`, `ENUM`, the types with a time zone, collections and LOBs cannot be read yet. [TYPES.md](TYPES.md) has the list.

[SUPPORT_MATRIX.md](SUPPORT_MATRIX.md) has the complete list.

## 1. Start a disposable server

```bash
docker run -d --name cubrid-first-use -e CUBRID_DB=testdb -p 127.0.0.1:33000:33000 cubrid/cubrid:11.4
until docker exec cubrid-first-use bash -c 'csql -u dba testdb -c "SELECT 1" && < /dev/tcp/127.0.0.1/33000' > /dev/null 2>&1; do sleep 2; done
```

The second command returns when the database answers and the broker, the process that programs connect to, accepts connections on port 33000. The database `testdb` has the user `dba` without a password, so use it for trials only.

## 2. Create a project

```bash
cargo new first-use
cd first-use
cargo add diesel@~2.4.1 --no-default-features
cargo add diesel-cubrid --git https://github.com/cubrid-lab/diesel-cubrid
```

## 3. Write the program

Replace `src/main.rs` with this:

```rust,no_run
use diesel::connection::SimpleConnection;
use diesel::prelude::*;
use diesel_cubrid::{Cubrid, CubridConnection};

diesel::table! {
    books (id) {
        id -> Integer,
        title -> Text,
        pages -> Nullable<Integer>,
    }
}

#[derive(Debug, Queryable, Selectable)]
#[diesel(table_name = books, check_for_backend(Cubrid))]
#[allow(dead_code)] // Only printed.
struct Book {
    id: i32,
    title: String,
    pages: Option<i32>,
}

#[derive(Insertable)]
#[diesel(table_name = books)]
struct NewBook<'a> {
    title: &'a str,
    pages: Option<i32>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut conn = CubridConnection::establish("cubrid://dba:@127.0.0.1:33000/testdb")?;
    conn.batch_execute(
        "CREATE TABLE books (
            id INT AUTO_INCREMENT PRIMARY KEY,
            title VARCHAR(200) NOT NULL,
            pages INT
        )",
    )?;

    // Create. CUBRID generates the key.
    diesel::insert_into(books::table)
        .values(NewBook { title: "Dune", pages: Some(412) })
        .execute(&mut conn)?;
    println!("new key: {:?}", conn.last_insert_id()?);

    // Both rows or none.
    conn.transaction(|conn| {
        diesel::insert_into(books::table)
            .values(vec![
                NewBook { title: "Emma", pages: Some(474) },
                NewBook { title: "토지", pages: None },
            ])
            .execute(conn)
    })?;

    // Read.
    let long: Vec<Book> = books::table
        .filter(books::pages.gt(400))
        .order(books::title.desc())
        .select(Book::as_select())
        .load(&mut conn)?;
    println!("long books: {long:?}");

    // Update and delete return the number of rows.
    let updated = diesel::update(books::table.filter(books::pages.is_null()))
        .set(books::pages.eq(6000))
        .execute(&mut conn)?;
    let deleted = diesel::delete(books::table.filter(books::title.eq("Emma"))).execute(&mut conn)?;
    let left: i64 = books::table.count().get_result(&mut conn)?;
    println!("updated {updated}, deleted {deleted}, left {left}");

    // Lets you run the program again.
    conn.batch_execute("DROP TABLE books")?;
    Ok(())
}
```

## 4. Run it

```bash
cargo run
```

It prints:

```text
new key: Some(1)
long books: [Book { id: 2, title: "Emma", pages: Some(474) }, Book { id: 1, title: "Dune", pages: Some(412) }]
updated 1, deleted 1, left 2
```

If the program stops halfway, the table stays. Step 5 removes it together with the server.

## 5. Remove the server

```bash
docker rm -f -v cubrid-first-use
```

`-v` also deletes the volume with the database.

## Your own database

The URL is `cubrid://user:password@host:port/database`. The port is the one of the broker. If `localhost` is refused although the server runs, write `127.0.0.1`: with a timeout, which is the default, the pinned driver revision tries only the first address of a name ([cubrid-rs#126](https://github.com/cubrid-lab/cubrid-rs/issues/126)). Percent-encode reserved characters in the user name and the password: `p@ss` becomes `p%40ss`. `?timeout=30` limits each request to 30 seconds. Keep a real password out of the source, for example with `std::env::var("DATABASE_URL")`.

## Next

- [Declaring tables](SCHEMA.md): `table!` for tables that exist already
- [Types and bound values](TYPES.md): which `table!` type belongs to which column type
- [Generated keys](GENERATED_KEYS.md): when `last_insert_id()` answers for an earlier row
- [Transactions, migrations and Rust 1.88 with a pool](SUPPORT_MATRIX.md)
- [Error codes](ERROR_CODES.md)
