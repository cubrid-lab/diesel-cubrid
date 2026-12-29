# Generated keys

CUBRID has no `RETURNING`. After an insert, read the key on the same connection:

```rust
diesel::insert_into(users::table).values(users::name.eq("Ada")).execute(conn)?;
let id = conn.last_insert_id()?;
```

`last_insert_id` runs `SELECT LAST_INSERT_ID()`. Observed on 11.4.7.1995 and 11.2.9.0866 and repeated by `tests/live/keys.rs` and `tests/live/upsert.rs`:

| Last insert on this connection | `last_insert_id()` |
|---|---|
| None yet, whatever other sessions did | `None` |
| One row | its key |
| Several rows in one statement | the key of the **first** row |
| Failed, for example on a unique key | unchanged: the key of an **earlier** insert |
| Brought its own key value | unchanged: the key of an **earlier** insert |
| Rolled back | the key of the row that no longer exists |
| `ON DUPLICATE KEY UPDATE` without a key value, which updated a stored row | a new key that **no row** has, not the key of the updated row |

- Call it only after the insert returned `Ok`, and only when the database generated the key. Otherwise the answer belongs to another row.
- After `ON DUPLICATE KEY UPDATE`, also check the row count. For a statement with one row, 1 is an insert and 2 is an update. After an update, read the key with a query. See [UPSERT.md](UPSERT.md#behavior).
- Used keys do not come back after a failure or a rollback, so gaps are normal.
- An insert on another connection never changes the answer.
- With a pool, use the same checked-out connection for the insert and for this call.
