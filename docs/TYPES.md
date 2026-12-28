# Types and bound values

## Mapping

Verified by `tests/live/types.rs` on 11.4.7.1995 and 11.2.9.0866, with `NULL` and boundary values, on databases with the locales `en_US.utf8` and `en_US` (ISO-8859-1).

| Diesel | Rust | Column | Driver value |
|---|---|---|---|
| `Bool` | `bool` | `SMALLINT` holding 0 or 1 | `Short` |
| `SmallInt` | `i16` | `SMALLINT` | `Short` |
| `Integer` | `i32` | `INT` | `Int` |
| `BigInt` | `i64` | `BIGINT` | `Long` |
| `Float` | `f32` | `FLOAT` | `Float` |
| `Double` | `f64` | `DOUBLE` | `Double` |
| `Text` | `String`, `&str` | `VARCHAR`, `CHAR` | `String` |
| `Binary` | `Vec<u8>`, `&[u8]` | `BIT VARYING` | `Bytes` |
| `Date` | `chrono::NaiveDate` | `DATE` | `Date` |
| `Time` | `chrono::NaiveTime` | `TIME` | `Time` |
| `Timestamp` | `chrono::NaiveDateTime` | `DATETIME`, `TIMESTAMP` | `Datetime`, `Timestamp` |

The last three need the `chrono` feature.

Reading widens where nothing can be lost: `i64` also reads `SMALLINT` and `INT`, `i32` also reads `SMALLINT`, and `f64` also reads `FLOAT`. This is needed because CUBRID returns `SUM` of an `INT` column as `INT`, while Diesel expects `BigInt`. Any other difference between the declared and the actual type is a deserialization error.

## Differences to know

- **Boolean:** CUBRID has no boolean column type. A value other than 0 and 1 is an error.
- **Empty bytes:** the server stores `NULL` when it is sent an empty byte string, so binding one is an error. An empty string stays empty.
- **`TIME`:** it stores whole seconds. A fraction is an error.
- **`DATETIME`:** it stores milliseconds. Smaller digits are cut.
- **Trailing spaces:** a `CHAR(n)` column pads its values with spaces.
- **`JSON`:** the broker announces it as a character type, so a `JSON` column reads and writes as `Text`. The server normalizes spacing. On a database that was not created with a UTF-8 locale, the server changes text outside ASCII in it. There is no mapping to a JSON type yet.
- **Bare bound value:** a bound value that stands alone in a select list, as in `select(7.into_sql::<Integer>())`, has no type on the server and is a deserialization error. Inside an expression or a filter it works.

## Not supported

`NUMERIC`, `DATETIMETZ`, `DATETIMELTZ`, `TIMESTAMPTZ`, `TIMESTAMPLTZ`, `SET`, `MULTISET`, `SEQUENCE`, `ENUM`, `BLOB` and `CLOB`. The driver carries them as text or raw bytes, and reading one as `Text` or `Binary` is an error. #18 decides about them.

## How values are bound

Values are bound on the server. The driver prepares the statement with `?` placeholders and sends each value with its type in a separate request field, so no value is ever part of the SQL text and this crate contains no escaping routine.

Evidence: `hostile_values_stay_values` writes quotes, backslashes, comment markers, a `DROP TABLE` attempt, control characters, combined and multi-byte characters and a value of 200,000 characters. Each one is stored, compared in a filter as text and as bytes, and read back unchanged. A text value with a NUL character round-trips as well.

If a driver update changed this path to interpolation, these tests would be the gate: they have to pass on the new revision before it is adopted. Writing an escaping routine in this crate instead is not an option without a new decision.
