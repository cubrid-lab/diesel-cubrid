# Upsert

Diesel's upsert functions do not compile with this crate: `on_conflict`, `on_conflict_do_nothing`, `do_update`, `replace_into` and `insert_or_ignore_into`. Send CUBRID's own statements with `sql_query` instead (#17). Decided on 2026-12-30 by the maintainer (@yeongseon) in [#24](https://github.com/cubrid-lab/diesel-cubrid/pull/24).

## Why not translate them

- **Another meaning.** `on_conflict(users::id)` reacts to one key and leaves a collision on any other key an error. `ON DUPLICATE KEY UPDATE` reacts to each unique key of the table and has no place to name one. In the test, a new row with `id` 2 changed the row with `id` 1, because both had the same `code`. The [CUBRID manual](https://github.com/CUBRID/cubrid-manual/blob/fe09d0426be26ab70bef8bc8bbeab4a6f9cb07ba/en/sql/query/insert.rst) advises against the clause for tables with more than one such key.
- **No `excluded`.** Most uses of `do_update` copy the new values with `excluded(..)`. CUBRID has no name for the new row: it rejects `VALUES(n)`, an alias and `excluded.n`.
- **No "do nothing".** CUBRID has no `INSERT IGNORE`.
- **`MERGE` has the right meaning, but another form.** A Diesel backend can only change what follows `INSERT INTO users`, so it cannot turn an insert into a `MERGE`.

A compile error is better than an update of the wrong row.

## What to write instead

`ON DUPLICATE KEY UPDATE`, for a table with one unique key. Bind a new value twice, once for each half:

```rust,no_run
use diesel::prelude::*;
use diesel::sql_types::{Integer, Text};
use diesel_cubrid::CubridConnection;

fn rename(conn: &mut CubridConnection, id: i32, name: &str) -> QueryResult<usize> {
    diesel::sql_query(
        "INSERT INTO users (id, name) VALUES (?, ?) ON DUPLICATE KEY UPDATE name = ?",
    )
    .bind::<Integer, _>(id)
    .bind::<Text, _>(name)
    .bind::<Text, _>(name)
    .execute(conn)
}
```

`MERGE`, for a table with several unique keys, or to name each value once. The casts tell the server the types of the bound values:

```sql
MERGE INTO users t
USING (SELECT CAST(? AS INT) AS id, CAST(? AS VARCHAR(200)) AS name) s
ON (t.id = s.id)
WHEN MATCHED THEN UPDATE SET t.name = s.name
WHEN NOT MATCHED THEN INSERT (id, name) VALUES (s.id, s.name)
```

## Behavior

Observed on 11.4.7.1995 and 11.2.9.0866. `tests/live/upsert.rs` repeats it in CI.

| Statement | Case | Rows that `execute` returns | Result |
|---|---|---|---|
| `ON DUPLICATE KEY UPDATE` | No collision | 1 | The row is inserted. |
| | Collision on any unique key | 2 | The stored row is updated. `n = n + 1` uses its old value. |
| | Collision with two rows | 2 | Only one of them is updated. |
| | `NULL` in a unique column | 1 | `NULL` never collides. |
| | Several rows in one statement | the sum | Each row is handled on its own. |
| | The update breaks another unique key | error | `UniqueViolation`; nothing changes. |
| | `UPDATE id = id`, to do nothing | 2 | The row stays as it was, but counts as updated. |
| `REPLACE` | No collision | 1 | The row is inserted. |
| | Collision | 1 and the number of deleted rows | The old rows are deleted. Columns that are not named get their default, not the old value. |
| `MERGE` | `ON` finds no row | 1 | The row is inserted. |
| | `ON` finds a row | 1 | The row is updated. |
| | Collision on a key that `ON` does not name | error | `UniqueViolation`; nothing changes. |

So a count of 2 does not mean two rows.

- **Do not use `last_insert_id()` after an update.** When a statement leaves the key to the server and `ON DUPLICATE KEY UPDATE` updates a stored row, the server has already generated a key for the new row. `last_insert_id()` returns that key, and **no row has it**. In the test the row with key 1 was updated, the answer was 3, and the next new row got 4. Use the answer only if `execute` returned 1 for a statement with one row. Otherwise read the key with a query on the unique column.
- **`MERGE` with two sessions:** both can find no row and insert. One of them then gets a `UniqueViolation` and can repeat the statement. This is an expectation, not a test result.

## When to look at this again

When CUBRID gets a way to name the new row or the key, or when Diesel lets a backend render the whole insert.
