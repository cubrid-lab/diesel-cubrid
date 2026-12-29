# Declaring tables

Diesel's command-line tool cannot read a CUBRID database, so you write the `table!` declarations yourself. This page shows how, and has two queries that do most of the typing. `tests/live/schema.rs` runs these queries as they are printed here and compares their result with declarations that then read and write the same tables.

## An example

```sql
CREATE TABLE books (
    id INT AUTO_INCREMENT PRIMARY KEY,
    title VARCHAR(200) NOT NULL,
    `type` CHAR(3),
    added DATETIME DEFAULT SYSDATETIME
);
```

```rust
diesel::table! {
    books (id) {
        id -> Integer,
        title -> Text,
        #[sql_name = "type"]
        kind -> Nullable<Text>,
        added -> Nullable<Timestamp>,
    }
}
```

- **Key:** the names in parentheses are the primary key. For a key of several columns write `books (shelf, place)`. Diesel needs at least one column there.
- **`NULL`:** a column without `NOT NULL` is `Nullable<..>`. If it is missing, the first `NULL` that you read is an error.
- **Order:** Diesel names each column in its statements, so the order does not have to be the one of the database. `#[derive(Queryable)]` goes by the order in `table!`.
- **Defaults and `AUTO_INCREMENT`** have no place in `table!`. Leave such a column out of the insert. The catalog view `db_attribute` has the default in `default_value`.
- **A column that you leave out** does not exist for Diesel. This is the way to use a table that has a column of an unsupported type.

## Get the columns from the database

Put the owner in upper case and the table in lower case, as the catalog has them. The query shows only tables that you may read. It works on 11.2 and 11.4.

```sql
SELECT CASE
        WHEN diesel_type IS NULL THEN CONCAT('// ', attr_name, ': ', data_type, ' has no mapping')
        WHEN is_nullable = 'YES' THEN CONCAT(attr_name, ' -> Nullable<', diesel_type, '>,')
        ELSE CONCAT(attr_name, ' -> ', diesel_type, ',')
    END AS declaration
FROM (
    SELECT attr_name, data_type, is_nullable, def_order,
        CASE data_type
            WHEN 'SHORT' THEN 'SmallInt'
            WHEN 'INTEGER' THEN 'Integer'
            WHEN 'BIGINT' THEN 'BigInt'
            WHEN 'FLOAT' THEN 'Float'
            WHEN 'DOUBLE' THEN 'Double'
            WHEN 'CHAR' THEN 'Text'
            WHEN 'STRING' THEN 'Text'
            WHEN 'JSON' THEN 'Text'
            WHEN 'BIT' THEN 'Binary'
            WHEN 'VARBIT' THEN 'Binary'
            WHEN 'DATE' THEN 'Date'
            WHEN 'TIME' THEN 'Time'
            WHEN 'DATETIME' THEN 'Timestamp'
            WHEN 'TIMESTAMP' THEN 'Timestamp'
        END AS diesel_type
    FROM db_attribute
    WHERE owner_name = 'DBA' AND class_name = 'books' AND attr_type = 'INSTANCE'
) AS books_columns
ORDER BY def_order
```

For the table above it returns one line for each column. `csql` prints quotes around each one.

```text
id -> Integer,
title -> Text,
type -> Nullable<Text>,
added -> Nullable<Timestamp>,
```

Then change what the query cannot know:

- A `SMALLINT` that holds only 0 and 1 can be `Bool`.
- A name that is not a Rust identifier needs another one, see [names](#names).
- A line such as `// price: NUMERIC has no mapping` is a column that Diesel cannot read. The comment can stay in `table!`. [TYPE_AUDIT.md](TYPE_AUDIT.md) shows how to read such a column through SQL.

[TYPES.md](TYPES.md) has the limits of each type, for example of `JSON` and `CHAR(n)`.

The columns of the primary key, in their order:

```sql
SELECT k.key_attr_name AS key_column
FROM db_index AS i
JOIN db_index_key AS k
    ON k.owner_name = i.owner_name AND k.class_name = i.class_name AND k.index_name = i.index_name
WHERE i.owner_name = 'DBA' AND i.class_name = 'books' AND i.is_primary_key = 'YES'
ORDER BY k.key_order
```

## Names

This crate puts backticks around each name, so reserved words, spaces and other signs work. CUBRID does not distinguish upper and lower case, also not between backticks, and stores names in lower case.

| In the database | In `table!` |
|---|---|
| A reserved word of CUBRID, such as `select` or `order` | Write it as it is. |
| A keyword of Rust such as `type`, a name with a space or another sign, or a column named like its table | Choose an identifier and put the real name in `#[sql_name = ".."]` above it. This works for columns and for the table. |
| A table of another owner | `#[sql_name = "sales.books"]` above `books (id) { .. }`. CUBRID reads the dot as the separator. |

Do not write `sales.books (id) { .. }` for a table of another owner. Diesel then puts the owner before each column too, and CUBRID refuses that: an insert works, but an update fails with error -494, `Attribute "sales" was not found`.

Two owners can have a table of the same name. In Rust, the names of the two modules must differ, so rename one:

```rust
diesel::table! {
    books (id) {
        id -> Integer,
    }
}
diesel::table! {
    #[sql_name = "sales.books"]
    sales_books (id) {
        id -> Integer,
    }
}
```

## Check a declaration

The compiler does not see the database. If a declared type does not fit its column, the first read fails with `DeserializationError`. A test that reads one row with all its columns finds this. The row must have no `NULL` where a type has to be checked.

## Recommendation: no helper for now

**Proposed, not decided.** The question of #12 is whether this crate should read the catalog itself.

| Option | For | Against |
|---|---|---|
| **Documentation with the two queries (recommended)** | No public API. Works with any client. The live tests keep the queries and the mapping correct. | You paste the result, and rename some columns by hand. |
| A function in this crate that returns the text of a declaration | Can choose identifiers and add `#[sql_name]` | A code generator is what the [requirements](../PRD.md#boundaries) exclude from the first releases. Joins, renamed columns and types of your own are lost each time it runs again. |
| Wait | Nothing to maintain | Each user writes the same query. |

Two things would be a reason to look again: requests from users with many tables, or a way to add a backend to Diesel's own tool.
