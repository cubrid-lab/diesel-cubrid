# Types and bound values

## Mapping

Verified by `tests/live/types.rs` on 11.4.7.1995 and 11.2.9.0866, with `NULL` and boundary values, on databases with the locales `en_US.utf8` and `en_US` (ISO-8859-1). The same tests passed on 11.0.17.0452 and 10.2.19.9052.

| Diesel | Rust | Column | Driver value |
|---|---|---|---|
| `Bool` | `bool` | `SMALLINT` holding 0 or 1 | `Short` |
| `SmallInt` | `i16` | `SMALLINT` | `Short` |
| `Integer` | `i32` | `INT` | `Int` |
| `BigInt` | `i64` | `BIGINT` | `Long` |
| `Float` | `f32` | `FLOAT` | `Float` |
| `Double` | `f64` | `DOUBLE` | `Double` |
| `Text` | `String`, `&str` | `VARCHAR`, `CHAR` | `String` |
| `Binary` | `Vec<u8>`, `&[u8]` | `BIT VARYING`, `BIT(n)` | `Bytes` |
| `Date` | `chrono::NaiveDate` | `DATE` | `Date` |
| `Time` | `chrono::NaiveTime` | `TIME` | `Time` |
| `Timestamp` | `chrono::NaiveDateTime` | `DATETIME`, `TIMESTAMP` | `Datetime`, `Timestamp` |

The last three need the `chrono` feature. `BIT(n)` is covered by `tests/live/schema.rs`. [SCHEMA.md](SCHEMA.md) shows how to write a `table!` declaration and has a query that prints its columns.

Reading widens where nothing can be lost: `i64` also reads `SMALLINT` and `INT`, `i32` also reads `SMALLINT`, and `f64` also reads `FLOAT`. This is needed because CUBRID returns `SUM` of an `INT` column as `INT`, while Diesel expects `BigInt`. Any other difference between the declared and the actual type is a deserialization error, with one exception for `NUMERIC` under [expressions with bound values](#expressions-with-bound-values).

## Differences to know

- **Boolean:** CUBRID has no boolean column type. A value other than 0 and 1 is an error. CUBRID 11.2 and 11.4 do not accept a `Bool` column or value as a condition: write `filter(flag.eq(true))` instead of `filter(flag)`, and `not(flag.eq(true))` instead of `not(flag)`.
- **Sums:** the server adds up in the type of the column, although Diesel declares the sum of `SMALLINT` and `INT` as `BigInt`. Two `SMALLINT` rows of 30,000 or two `INT` rows of 2,000,000,000 fail with error -458. Widen the column first: `sql::<Nullable<BigInt>>("SUM(CAST(n AS BIGINT))")`.
- **Empty bytes:** the server stores `NULL` when it is sent an empty byte string, so binding one is an error. An empty string stays empty.
- **`TIME`:** it stores whole seconds. A fraction is an error.
- **`DATETIME`:** it stores milliseconds. Smaller digits are cut.
- **Trailing spaces:** a `CHAR(n)` column pads its values with spaces.
- **`JSON`:** the broker announces it as a character type, so a `JSON` column reads and writes as `Text`. The server normalizes spacing. On a database that was not created with a UTF-8 locale, the server changes text outside ASCII in it without an error, and changes it again each time the result is written back. Keep such text in a `VARCHAR` column there. There is no mapping to a JSON type yet.

## Expressions with bound values

Diesel binds the 1 in `id + 1`. The server then does not know the type of the column in advance and sends a type with each value. The driver reads it, so these work as usual, also when the result is `NULL`: `id + 1`, `sum(id * 2)`, `max(id + 1)`, `COALESCE(n, ?)` and a bound value alone in a select list.

- **`GROUP BY` on an indexed column gives wrong results without an error.** When the server uses an index for the grouping, an aggregate over such an expression ignores every row: `sum(n + 1)`, `max(n + 1)` and similar are `NULL`, `count(n + 1)` is 0, and a `HAVING` with one drops the group. The server does this on 10.2, 11.0, 11.2 and 11.4. Grouping by the primary key is enough. Give the value a type: `sql::<Nullable<Integer>>("SUM(n + CAST(").bind::<Integer, _>(1).sql(" AS INT))")`. Aggregates of plain columns are not affected.
- **`case_when` with a bound branch:** `case_when(cond, id).otherwise(6)` is a deserialization error, because the server turns the numbers into text. Use `sql::<Integer>("6")` for the branch.
- **`NUMERIC`:** in such an expression, a `NUMERIC` result reads as `Text`, because the driver does not say which of the two it was.

## Not supported

`NUMERIC`, `DATETIMETZ`, `DATETIMELTZ`, `TIMESTAMPTZ`, `TIMESTAMPLTZ`, `SET`, `MULTISET`, `SEQUENCE`, `ENUM`, `BLOB` and `CLOB`. Reading one of these columns is a deserialization error, whatever type is declared. [TYPE_AUDIT.md](TYPE_AUDIT.md) shows what the driver returns for them, how to read and write them through SQL functions, and which mapping it recommends.

## How values are bound

Values are bound on the server. The driver prepares the statement with `?` placeholders and sends each value with its type in a separate request field, so no value is ever part of the SQL text and this crate contains no escaping routine.

Evidence: `hostile_values_stay_values` writes quotes, backslashes, comment markers, a `DROP TABLE` attempt, control characters, combined and multi-byte characters and a value of 200,000 characters. Each one is stored, compared in a filter as text and as bytes, and read back unchanged. A text value with a NUL character round-trips as well.

If a driver update changed this path to interpolation, these tests would be the gate: they have to pass on the new revision before it is adopted. Writing an escaping routine in this crate instead is not an option without a new decision.
