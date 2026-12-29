# Type audit

What happens to the types that this crate does not map, and what it should do about them (#18). `tests/live/type_audit.rs` executes each case with cubrid-rs revision `0e490ac` and prints each value on a line that starts with `audit |`. Servers: TODO(ci) builds of 11.4 and 11.2.

The recommendations are proposals. None of them is implemented.

## Results

"Kept" means that a value which the driver has read, bound and read again is the same value.

| Type | What the driver returns | Kept | Through Diesel today | Recommendation |
|---|---|---|---|---|
| `NUMERIC(p,s)` | `String` with each digit, `1.5000` for 1.5 in `NUMERIC(10,4)`. 38 digits come back unchanged. | Yes | Reading is an error. Writing works through a column declared `Text`. | **Map** Diesel's `Numeric` to `bigdecimal::BigDecimal`, behind a feature. |
| `DATETIMETZ`, `TIMESTAMPTZ` | The local date and time, and the zone as text: `-05:00` or a region name with its abbreviation. The two readings of an hour that a clock change repeats stay different. | Yes | Reading is an error. Writing a `DATETIMETZ` works through a column declared `Text`. | **Exclude for now.** Diesel has no general type with a time zone, so this crate would need a SQL type of its own. |
| `DATETIMELTZ`, `TIMESTAMPLTZ` | The same, in the time zone of the session. After `SET TIME ZONE` the same row reads differently. | Yes | Reading is an error. | **Exclude.** The value depends on a session setting that this crate does not control. |
| `JSON` | `String`. The server announces a character type and normalizes the text. | Yes, for objects and text | Reads and writes as `Text` | **Keep `Text`.** Diesel's `Json` with `serde_json::Value` can follow behind a feature. |
| `SET`, `MULTISET`, `SEQUENCE` | `Collection` with its kind, element type and elements | Yes | Reading is an error. | **Exclude.** Diesel has no general collection type. |
| `ENUM` | `String` with the text of the value | Yes | Reading is an error. Writing works through a column declared `Text`. | **Allow `Text`** to read the column. The check in `src/types.rs` refuses it today. |
| `BLOB`, `CLOB` | `Lob` with the size and the server's name for the file, not the content | The content is copied | Reading is an error. | **Exclude.** Use the SQL functions below. |

## Without a mapping

A column declared as `Text` can insert into `NUMERIC`, `ENUM` and zoned columns, because the server converts what is bound. To read, convert in SQL:

```rust
let price = sql::<Text>("CAST(price AS VARCHAR)");      // NUMERIC
let color = sql::<Text>("CAST(color AS VARCHAR(10))");  // ENUM
let note = sql::<Text>("CLOB_TO_CHAR(note)");           // CLOB
let image = sql::<Binary>("BLOB_TO_BIT(image)");        // BLOB
```

To write a LOB, send `CHAR_TO_CLOB(?)` or `BIT_TO_BLOB(?)` with `sql_query` and bind a `Text` or `Binary` value.

## Details

TODO(ci): each line needs the result that the live job printed. Remove a line if both servers do not agree and say so instead.

| Question | Result |
|---|---|
| `NUMERIC(10,4)`: `1.23456` bound as text | TODO(ci) |
| `NUMERIC(10,4)`: `1000000` bound as text | TODO(ci) |
| `SUM`, `AVG` and `v * 2` of a `NUMERIC(10,4)` | TODO(ci) |
| `CAST(v AS DATETIME)` of `10:00 -05:00` in a session at `+09:00` | TODO(ci) |
| `JSON`: `12345678901234567890`, a number of 30 digits, `1.0`, `1e2` | TODO(ci) |
| `JSON`: an object with the same key twice | TODO(ci) |
| `JSON`: the value `null` against SQL `NULL` | TODO(ci) |
| `JSON`: text that is not JSON, and a filter that compares with text | TODO(ci) |
| An empty `SET`, bound again | TODO(ci) |
| `TABLE(v)` and `CAST(v AS VARCHAR(20))` of a `SET` | TODO(ci) |
| `ENUM`: `ORDER BY`, `v < 'yellow'`, a text that is not in the list | TODO(ci) |

## Driver

Two defects with these types are fixed in the revision that this crate uses: [cubrid-rs#99](https://github.com/cubrid-lab/cubrid-rs/issues/99) (collections and LOBs were raw bytes) and [cubrid-rs#104](https://github.com/cubrid-lab/cubrid-rs/issues/104) (zoned values could not be read).

What is left:

- For an expression with a bound value, the driver does not say which type the server sent. A `NUMERIC` result cannot be told from text there. A `Numeric` mapping has to accept the text of such an expression if it is a number.
- The driver reads neither the content of a LOB nor a collection inside a collection. Its [roadmap](https://github.com/cubrid-lab/cubrid-rs/blob/main/docs/ROADMAP.md) lists both as not implemented. The functions above cover LOBs.
