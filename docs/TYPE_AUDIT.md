# Type audit

What happens to the types that this crate does not map, and what it should do about them (#18). `tests/live/type_audit.rs` executes each case and prints each value on a line that starts with `audit |`. The results on this page were recorded with cubrid-rs revision `0e490ac`. CI repeats the tests with the pinned revision. Servers: 11.4.7.1995-f39ab8c and 11.2.9.0866-ef544a1, each with a database of the locale `en_US`, which is not UTF-8. Both gave the same results.

The recommendations are proposals. None of them is implemented.

## Results

"Kept" means that a value which the driver has read, bound and read again is the same value.

| Type | What the driver returns | Kept | Through Diesel today | Recommendation |
|---|---|---|---|---|
| `NUMERIC(p,s)` | `String` with each digit, `1.5000` for 1.5 in `NUMERIC(10,4)`. 38 digits come back unchanged. | Yes | Reading is an error. Writing works through a column declared `Text`. | **Map** Diesel's `Numeric` to `bigdecimal::BigDecimal`, behind a feature. |
| `DATETIMETZ`, `TIMESTAMPTZ` | The local date and time, and the zone as text: `-05:00` or a region name with its abbreviation. The two readings of an hour that a clock change repeats stay different. | Yes | Reading is an error. Writing a `DATETIMETZ` works through a column declared `Text`. | **Exclude for now.** Diesel has no general type with a time zone, so this crate would need a SQL type of its own. |
| `DATETIMELTZ`, `TIMESTAMPLTZ` | The same, in the time zone of the session. After `SET TIME ZONE` the same row reads differently. | Yes | Reading is an error. | **Exclude.** The value depends on a session setting that this crate does not control. |
| `JSON` | `String`. The server announces a character type and normalizes the text. | ASCII text: yes. Other text: not on a database without a UTF-8 locale. There the server [changes it](TYPES.md#differences-to-know), and changes it again each time it is written back. | Reads and writes as `Text`, with the same limit | **Keep `Text`.** Diesel's `Json` with `serde_json::Value` can follow behind a feature. It would have the same limit. |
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

The live tests compare these results too. "Text" means a `String` from the driver.

| Question | Result |
|---|---|
| `NUMERIC(10,4)`: `1.23456` bound as text | Stored as `1.2346`, without an error |
| `NUMERIC(10,4)`: `1000000` bound as text | Error -494, "Cannot coerce host var to type numeric" |
| `SUM`, `AVG` and `v * 2` of 1.5 in a `NUMERIC(10,4)` | `1.5000` as text, 1.5 as `Double`, `3.0000` as text |
| `DATETIMETZ` and `TIMESTAMPTZ`: 01:30 in `America/New_York` on 2026-11-01, when the clock goes back, as `EDT` and as `EST` | Two different values. Each keeps its abbreviation, also after binding. |
| `CAST(v AS DATETIME)` of `10:00 -05:00` in a session at `+09:00` | `10:00`. The local time stays and the offset is lost. |
| `JSON`: `"한글"` on a database without a UTF-8 locale | `"í??ê¸?"`, and other text again after binding that |
| `JSON`: `12345678901234567890`, `123456789012345678901234567890`, `[1.0, 0.1, 1e2]` | Unchanged, `1.2345678901234566e29` (digits are lost), `[1.0,0.1,100.0]` |
| `JSON`: an object with the same key twice | Error -494 |
| `JSON`: the value `null` against SQL `NULL` | The text `null` against `NULL` |
| `JSON`: text that is not JSON | Error -494, "Cannot coerce host var to type json" |
| `JSON`: a filter that compares with the text of the same object, its keys in another order | No row |
| An empty `SET`, bound again | The same value |
| `TABLE(v)` and `CAST(v AS VARCHAR(20))` of a `SET` | One row for each element; error -494 |
| `ENUM('red', 'yellow', 'blue')`: `ORDER BY v` | `NULL`, red, yellow, blue: the order of the list |
| The same column: `v < ?` with the text `yellow` | blue and red: the order of the alphabet |
| The same column: a text that is not in the list | Error -181 |

## Driver

Two defects with these types are fixed in the revision that this crate uses: [cubrid-rs#99](https://github.com/cubrid-lab/cubrid-rs/issues/99) (collections and LOBs were raw bytes) and [cubrid-rs#104](https://github.com/cubrid-lab/cubrid-rs/issues/104) (zoned values could not be read).

What is left:

- For an expression with a bound value, the driver does not say which type the server sent. A `NUMERIC` result cannot be told from text there. A `Numeric` mapping has to accept the text of such an expression if it is a number.
- The driver reads neither the content of a LOB nor a collection inside a collection. Its [roadmap](https://github.com/cubrid-lab/cubrid-rs/blob/main/docs/ROADMAP.md) lists both as not implemented. The functions above cover LOBs.
