//! The queries and the mapping of `docs/SCHEMA.md`.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use diesel::connection::SimpleConnection;
use diesel::prelude::*;
use diesel::sql_types::Text;

use crate::{Tables, connect, url};

#[derive(Debug, QueryableByName)]
struct Line {
    #[diesel(sql_type = Text)]
    text_line: String,
}

const PAGE: &str = include_str!("../../docs/SCHEMA.md");

/// Runs the query of the page that returns `column`, for another table.
fn run(column: &str, owner: &str, table: &str) -> Vec<String> {
    let alias = format!(" AS {column}\n");
    let query = PAGE.split("```").find(|block| block.contains(&alias)).unwrap();
    let mut query = query.strip_prefix("sql\n").unwrap().to_owned();
    for (printed, wanted) in [
        (alias, " AS text_line\n".to_owned()),
        ("owner_name = 'DBA'".to_owned(), format!("owner_name = '{owner}'")),
        ("class_name = 'books'".to_owned(), format!("class_name = '{table}'")),
    ] {
        assert_eq!(query.matches(&printed).count(), 1, "{printed}");
        query = query.replace(&printed, &wanted);
    }
    let lines: Vec<Line> = diesel::sql_query(query).load(&mut connect()).unwrap();
    let lines: Vec<String> = lines.into_iter().map(|line| line.text_line).collect();
    println!("schema | {column} | {owner}.{table} | {lines:?}");
    lines
}

fn columns(owner: &str, table: &str) -> Vec<String> {
    run("declaration", owner, table)
}

fn key(owner: &str, table: &str) -> Vec<String> {
    run("key_column", owner, table)
}

/// Declares a table and keeps the text of its column lines in `DECLARED`.
macro_rules! declare {
    ($name:ident ($key:ident) { $($column:ident -> $kind:ident $(<$inner:ident>)?,)+ }) => {
        diesel::table! { $name ($key) { $($column -> $kind $(<$inner>)?,)+ } }
        const DECLARED: &[&str] = &[$(concat!(
            stringify!($column), " -> ", stringify!($kind) $(, "<", stringify!($inner), ">")?, ","
        )),+];
    };
}

/// What the query prints is a declaration that writes and reads the column.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn numbers_text_and_bytes() {
    declare! {
        dc_schema_values (id) {
            id -> Integer,
            c_small -> SmallInt,
            c_big -> Nullable<BigInt>,
            c_float -> Nullable<Float>,
            c_double -> Nullable<Double>,
            c_char -> Nullable<Text>,
            c_varchar -> Text,
            c_json -> Nullable<Text>,
            c_bit -> Nullable<Binary>,
            c_varbit -> Nullable<Binary>,
        }
    }
    use dc_schema_values::{dsl, table};
    let definition = "id INT AUTO_INCREMENT PRIMARY KEY, c_small SMALLINT NOT NULL, \
                      c_big BIGINT, c_float FLOAT, c_double DOUBLE, c_char CHAR(3), \
                      c_varchar VARCHAR(20) NOT NULL, c_json JSON, c_bit BIT(16), \
                      c_varbit BIT VARYING(80)";
    let _tables = Tables::create(&[("dc_schema_values", definition)]);
    assert_eq!(columns("DBA", "dc_schema_values"), DECLARED);
    assert_eq!(key("DBA", "dc_schema_values"), ["id"]);

    let values = (
        dsl::c_small.eq(-2),
        dsl::c_big.eq(3),
        dsl::c_float.eq(0.5),
        dsl::c_double.eq(0.25),
        dsl::c_char.eq("abc"),
        dsl::c_varchar.eq("한글"),
        dsl::c_json.eq("[1]"),
        dsl::c_bit.eq(vec![0_u8, 0xff]),
        dsl::c_varbit.eq(vec![1_u8, 2, 3]),
    );
    let conn = &mut connect();
    assert_eq!(diesel::insert_into(table).values(values).execute(conn), Ok(1));
    let row = (
        1,
        -2_i16,
        Some(3_i64),
        Some(0.5_f32),
        Some(0.25_f64),
        Some("abc".to_owned()),
        "한글".to_owned(),
        Some("[1]".to_owned()),
        Some(vec![0_u8, 0xff]),
        Some(vec![1_u8, 2, 3]),
    );
    assert_eq!(table.first(conn), Ok(row));
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn dates_and_times() {
    declare! {
        dc_schema_dates (id) {
            id -> Integer,
            c_date -> Nullable<Date>,
            c_time -> Nullable<Time>,
            c_datetime -> Nullable<Timestamp>,
            c_timestamp -> Timestamp,
        }
    }
    use dc_schema_dates::table;
    let definition = "id INT PRIMARY KEY, c_date DATE, c_time TIME, c_datetime DATETIME, \
                      c_timestamp TIMESTAMP NOT NULL";
    let _tables = Tables::create(&[("dc_schema_dates", definition)]);
    assert_eq!(columns("DBA", "dc_schema_dates"), DECLARED);

    let date = NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();
    let seconds = date.and_hms_opt(23, 59, 58).unwrap();
    let millis = date.and_hms_milli_opt(23, 59, 58, 123).unwrap();
    type Row = (i32, Option<NaiveDate>, Option<NaiveTime>, Option<NaiveDateTime>, NaiveDateTime);
    let row: Row = (1, Some(date), Some(seconds.time()), Some(millis), seconds);
    let conn = &mut connect();
    let values = (
        dc_schema_dates::id.eq(row.0),
        dc_schema_dates::c_date.eq(row.1),
        dc_schema_dates::c_time.eq(row.2),
        dc_schema_dates::c_datetime.eq(row.3),
        dc_schema_dates::c_timestamp.eq(row.4),
    );
    assert_eq!(diesel::insert_into(table).values(values).execute(conn), Ok(1));
    assert_eq!(table.first::<Row>(conn), Ok(row));
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn the_example_of_the_page() {
    let mut blocks = PAGE.split("```");
    let definition = blocks.find(|block| block.contains("CREATE TABLE books (")).unwrap();
    let printed = blocks.find_map(|block| block.strip_prefix("text\n")).unwrap();
    let (_, definition) = definition.split_once('(').unwrap();
    let (definition, _) = definition.rsplit_once(");").unwrap();
    let _tables = Tables::create(&[("dc_schema_books", definition)]);
    assert_eq!(columns("DBA", "dc_schema_books"), printed.lines().collect::<Vec<_>>());
    assert_eq!(key("DBA", "dc_schema_books"), ["id"]);
}

/// `tests/live/type_audit.rs` shows that Diesel cannot read these.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn unsupported_types_are_reported() {
    let types = [
        ("n", "NUMERIC(10,4)", "NUMERIC"),
        ("e", "ENUM('red', 'blue')", "ENUM"),
        ("dtz", "DATETIMETZ", "DATETIMETZ"),
        ("dltz", "DATETIMELTZ", "DATETIMELTZ"),
        ("ttz", "TIMESTAMPTZ", "TIMESTAMPTZ"),
        ("tltz", "TIMESTAMPLTZ", "TIMESTAMPLTZ"),
        ("s", "SET(INT)", "SET"),
        ("m", "MULTISET(INT)", "MULTISET"),
        ("l", "SEQUENCE(INT)", "SEQUENCE"),
        ("b", "BLOB", "BLOB"),
        ("c", "CLOB", "CLOB"),
    ];
    let definition = types.map(|(name, sql_type, _)| format!("{name} {sql_type}")).join(", ");
    let _tables = Tables::create(&[("dc_schema_unsupported", &definition)]);
    let wanted = types.map(|(name, _, shown)| format!("// {name}: {shown} has no mapping"));
    assert_eq!(columns("DBA", "dc_schema_unsupported"), wanted);
    assert_eq!(key("DBA", "dc_schema_unsupported"), [""; 0]);
}

/// The order is the one of `SELECT *`, also after a column was put in front, and the key has an
/// order of its own.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn the_order_of_columns_and_keys() {
    let table = "dc_schema_order";
    let _tables = Tables::create(&[(table, "b INT, c INT, PRIMARY KEY (c, b)")]);
    let conn = &mut connect();
    conn.batch_execute(&format!("ALTER TABLE {table} ADD COLUMN a INT FIRST")).unwrap();
    conn.batch_execute(&format!("ALTER TABLE {table} ADD COLUMN bb INT AFTER b")).unwrap();
    let wanted =
        ["a -> Nullable<Integer>,", "b -> Integer,", "bb -> Nullable<Integer>,", "c -> Integer,"];
    assert_eq!(columns("DBA", table), wanted);
    assert_eq!(key("DBA", table), ["c", "b"]);

    let mut client = cubrid_client::Client::connect(&url()).unwrap();
    let all = client.query(&format!("SELECT * FROM {table}"), &[]).unwrap();
    let names: Vec<&str> = all.columns.iter().map(|column| column.name.as_str()).collect();
    assert_eq!(names, ["a", "b", "bb", "c"]);
}

/// Reserved words, spaces, a dash, and a name that is a keyword in Rust.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn quoted_names() {
    diesel::table! {
        #[sql_name = "dc_schema quoted-names"]
        quoted (id) {
            id -> Integer,
            select -> Nullable<Integer>,
            #[sql_name = "type"]
            kind -> Nullable<Text>,
            #[sql_name = "Low Cost"]
            low_cost -> Nullable<Integer>,
        }
    }
    let definition = "id INT PRIMARY KEY, `select` INT, `type` VARCHAR(5), `Low Cost` INT";
    let _tables = Tables::create(&[("`dc_schema quoted-names`", definition)]);
    let wanted = [
        "id -> Integer,",
        "select -> Nullable<Integer>,",
        "type -> Nullable<Text>,",
        "low cost -> Nullable<Integer>,",
    ];
    assert_eq!(columns("DBA", "dc_schema quoted-names"), wanted);
    assert_eq!(key("DBA", "dc_schema quoted-names"), ["id"]);

    let conn = &mut connect();
    let row =
        (quoted::id.eq(1), quoted::select.eq(2), quoted::kind.eq("a"), quoted::low_cost.eq(3));
    assert_eq!(diesel::insert_into(quoted::table).values(row).execute(conn), Ok(1));
    let changed = diesel::update(quoted::table.filter(quoted::select.eq(2)))
        .set(quoted::low_cost.eq(quoted::low_cost + 1));
    assert_eq!(changed.execute(conn), Ok(1));
    let stored = quoted::table.filter(quoted::kind.eq("a")).first(conn);
    assert_eq!(stored, Ok((1, Some(2), Some("a".to_owned()), Some(4))));
}

/// A user whose tables were created after it, so they are dropped before it.
struct User(&'static str);

impl User {
    fn create(name: &'static str) -> Self {
        connect().batch_execute(&format!("CREATE USER `{name}`")).expect("create user");
        Self(name)
    }
}

impl Drop for User {
    fn drop(&mut self) {
        let dropped = connect().batch_execute(&format!("DROP USER `{}`", self.0));
        if !std::thread::panicking() {
            dropped.expect("drop user");
        }
    }
}

/// Writes, changes, reads and deletes through a declaration with the columns `id` and `n`.
macro_rules! use_table {
    ($module:ident, $n:expr) => {{
        let conn = &mut connect();
        let row = ($module::id.eq(1), $module::n.eq($n));
        assert_eq!(diesel::insert_into($module::table).values(row).execute(conn), Ok(1));
        let mine = $module::table.filter($module::id.eq(1));
        let changed = diesel::update(mine).set($module::n.eq($module::n + 1)).execute(conn);
        assert_eq!(changed, Ok(1));
        assert_eq!($module::table.select($module::n).load(conn), Ok(vec![$n + 1]));
        assert_eq!(mine.count().get_result(conn), Ok(1_i64));
        assert_eq!(diesel::delete(mine).execute(conn), Ok(1));
    }};
}

/// Two owners have a table of the same name. Each declaration reaches its own.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn names_with_an_owner() {
    diesel::table! {
        #[sql_name = "dba.dc_schema_same"]
        ours (id) {
            id -> Integer,
            n -> Integer,
        }
    }
    diesel::table! {
        #[sql_name = "dc_schema_user.dc_schema_same"]
        theirs (id) {
            id -> Integer,
            n -> BigInt,
        }
    }
    let _user = User::create("dc_schema_user");
    let _tables = Tables::create(&[
        ("dba.dc_schema_same", "id INT PRIMARY KEY, n INT NOT NULL"),
        ("dc_schema_user.dc_schema_same", "id INT PRIMARY KEY, n BIGINT NOT NULL"),
    ]);
    assert_eq!(columns("DBA", "dc_schema_same"), ["id -> Integer,", "n -> Integer,"]);
    assert_eq!(columns("DC_SCHEMA_USER", "dc_schema_same"), ["id -> Integer,", "n -> BigInt,"]);
    assert_eq!(key("DC_SCHEMA_USER", "dc_schema_same"), ["id"]);

    use_table!(ours, 1_i32);
    use_table!(theirs, 5_000_000_000_i64);
}

/// `table!` with an owner writes a column as `owner`.`table`.`column`, which CUBRID refuses.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn an_owner_outside_sql_name_is_refused() {
    diesel::table! {
        dba.dc_schema_three_parts (id) {
            id -> Integer,
            n -> Integer,
        }
    }
    let table = "dba.dc_schema_three_parts";
    let _tables = Tables::create(&[(table, "id INT PRIMARY KEY, n INT NOT NULL")]);

    use dc_schema_three_parts::dsl;
    let update = diesel::update(dsl::dc_schema_three_parts.filter(dsl::id.eq(1))).set(dsl::n.eq(2));
    let error = update.execute(&mut connect()).unwrap_err().to_string();
    assert!(error.contains(r#""dba" was not found"#), "{error}");
}
