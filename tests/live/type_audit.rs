//! What happens to the types that this crate does not map (`docs/TYPE_AUDIT.md`).
//!
//! Each test stores values, reads them with the driver, binds what it read and reads that
//! again. Every value is printed as a line that starts with `audit |` before anything is
//! compared, so the log of a failed run holds the evidence too.

use cubrid_client::Client;
use cubrid_protocol::constants::DataType;
use cubrid_protocol::value::{Collection, CollectionKind, LobKind, Value};
use diesel::dsl::sql;
use diesel::prelude::*;
use diesel::result::Error;
use diesel::sql_types::{BigInt, Binary, Double, Integer, SmallInt, Text};

use crate::{Tables, connect, url};

type RoundTrip = (DataType, Value, Result<Value, String>);

/// A table with one column of an unmapped type.
struct Audit {
    client: Client,
    table: &'static str,
    sql_type: &'static str,
    _table: Tables,
}

impl Audit {
    fn new(table: &'static str, sql_type: &'static str) -> Self {
        let created = Tables::create(&[(table, &format!("id INT PRIMARY KEY, v {sql_type}"))]);
        let mut client = Client::connect(&url()).unwrap();
        client.execute("SET TIME ZONE '+09:00'", &[]).unwrap();
        Self { client, table, sql_type, _table: created }
    }

    fn read(&mut self, id: i32) -> (DataType, Value) {
        let query = format!("SELECT v FROM {} WHERE id = {id}", self.table);
        let mut result = self.client.query(&query, &[]).unwrap();
        (result.columns[0].column_type, result.rows.remove(0).remove(0))
    }

    /// Stores SQL expressions in the rows 1, 2, .. and returns the column type, what the
    /// driver reads, and what it reads after binding that value to another row.
    fn round_trips(&mut self, expressions: &[&str]) -> Vec<RoundTrip> {
        let insert = format!("INSERT INTO {} VALUES", self.table);
        let mut results = Vec::new();
        for (id, expression) in (1..).zip(expressions) {
            if let Err(error) = self.client.execute(&format!("{insert} ({id}, {expression})"), &[])
            {
                println!("audit | {} | {expression} | error: {error}", self.sql_type);
                results.push((DataType::Null, Value::Null, Err(error.to_string())));
                continue;
            }
            let (column_type, value) = self.read(id);
            let copy = [Value::Int(id + 100), value.clone()];
            let bound = self.client.execute(&format!("{insert} (?, ?)"), &copy);
            let again = bound.map(|_| self.read(id + 100).1).map_err(|error| error.to_string());
            let kept = match &again {
                Ok(again) if *again == value => "same after binding".to_owned(),
                other => format!("CHANGED: {other:?}"),
            };
            println!(
                "audit | {} | {expression} | {column_type:?} | {value:?} | {kept}",
                self.sql_type
            );
            results.push((column_type, value, again));
        }
        results
    }

    /// Prints and returns the result of a statement in which `{t}` stands for the table. An
    /// error is a result too.
    fn show(&mut self, statement: &str, binds: &[Value]) -> String {
        let query = statement.replace("{t}", self.table);
        let shown = match self.client.query(&query, binds) {
            Ok(result) => format!("{:?}", result.rows),
            Err(error) => format!("error: {error}"),
        };
        println!("audit | {} | {statement} {binds:?} | {shown}", self.sql_type);
        shown
    }
}

/// Reads one expression of row 1 through Diesel.
macro_rules! load {
    ($audit:expr, $expression:expr, $sql:ty => $rust:ty) => {{
        let query = format!("{} FROM {} WHERE id = 1", $expression, $audit.table);
        diesel::select(sql::<$sql>(&query)).get_result::<$rust>(&mut connect())
    }};
}

/// The column cannot be read through Diesel, whatever type is declared for it.
macro_rules! refused {
    ($audit:expr, $($sql:ty => $rust:ty),+ $(,)?) => {$(
        let result = load!($audit, "v", $sql => $rust);
        assert!(matches!(result, Err(Error::DeserializationError(_))), "{result:?}");
    )+};
}

fn texts(results: &[RoundTrip]) -> Vec<String> {
    results.iter().map(|(_, value, _)| value.to_string()).collect()
}

fn assert_round_trips(results: &[RoundTrip], wanted: DataType) {
    for (column_type, value, again) in results {
        assert_eq!(*column_type, wanted);
        assert_eq!(Ok(value), again.as_ref());
    }
}

fn assert_server_error(shown: &str, code: i32) {
    assert!(shown.contains(&format!("server error {code}: ")), "{shown}");
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn numeric() {
    let mut audit = Audit::new("dc_audit_numeric", "NUMERIC(10,4)");
    let small = audit.round_trips(&["1.5", "-0.0001", "0", "999999.9999", "NULL"]);
    let mut wide = Audit::new("dc_audit_numeric_38", "NUMERIC(38,0)");
    let digits = "12345678901234567890123456789012345678";
    let large = wide.round_trips(&[digits, &format!("-{digits}")]);
    let mut fraction = Audit::new("dc_audit_numeric_38_38", "NUMERIC(38,38)");
    let tiny = fraction.round_trips(&[&format!("'0.{digits}'")]);

    // Too many digits, bound as text.
    audit.show("INSERT INTO {t} VALUES (201, ?)", &["1.23456".into()]);
    let rounded = audit.show("SELECT v FROM {t} WHERE id = 201", &[]);
    let too_large = audit.show("INSERT INTO {t} VALUES (202, ?)", &["1000000".into()]);
    let computed = audit.show("SELECT SUM(v), AVG(v), v * 2 FROM {t} WHERE id = 1 GROUP BY v", &[]);
    audit.show("SELECT CAST(v AS VARCHAR), CAST(v AS DOUBLE) FROM {t} WHERE id = 1", &[]);

    for results in [&small, &large, &tiny] {
        assert_round_trips(results, DataType::Numeric);
    }
    let small = texts(&small);
    assert_eq!((&*small[0], &*small[3], &*small[4]), ("1.5000", "999999.9999", "NULL"));
    assert_eq!((small[1].parse(), small[2].parse()), (Ok(-0.0001), Ok(0.0)));
    assert_eq!(texts(&large), [digits.to_owned(), format!("-{digits}")]);
    assert!(texts(&tiny)[0].ends_with(&format!(".{digits}")));
    assert_eq!(rounded, r#"[[String("1.2346")]]"#);
    assert_server_error(&too_large, -494);
    assert_eq!(computed, r#"[[String("1.5000"), Double(1.5), String("3.0000")]]"#);

    refused!(audit, Text => String, Double => f64, Integer => i32, BigInt => i64);
    // The way around it: every digit as text.
    let text = load!(wide, "CAST(v AS VARCHAR)", Text => String);
    assert_eq!(text, Ok(digits.to_owned()));
}

/// The value keeps its zone. The two offsets of the hour that a clock change repeats stay
/// apart.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn values_with_a_time_zone() {
    let fold = |literal: &str| {
        ["EDT", "EST"].map(|name| literal.replace("{zone}", &format!("America/New_York {name}")))
    };
    let datetime_fold = fold("DATETIMETZ'2026-11-01 01:30:00.123 {zone}'");
    let timestamp_fold = fold("TIMESTAMPTZ'2026-11-01 01:30:00 {zone}'");
    let mut datetime = Audit::new("dc_audit_datetimetz", "DATETIMETZ");
    let datetimes = datetime.round_trips(&[
        "DATETIMETZ'2026-12-28 10:00:00.123 -05:00'",
        "DATETIMETZ'2026-12-28 10:00:00.123 Asia/Seoul'",
        &datetime_fold[0],
        &datetime_fold[1],
    ]);
    let mut timestamp = Audit::new("dc_audit_timestamptz", "TIMESTAMPTZ");
    let timestamps = timestamp.round_trips(&[
        "TIMESTAMPTZ'2026-12-28 10:00:00 -05:00'",
        "TIMESTAMPTZ'2026-12-28 10:00:00 Asia/Seoul'",
        &timestamp_fold[0],
        &timestamp_fold[1],
    ]);
    // The session is at +09:00, but the value keeps its local time and loses the offset.
    let local = datetime.show("SELECT CAST(v AS DATETIME) FROM {t} WHERE id = 1", &[]);

    for (results, wanted) in
        [(&datetimes, DataType::DatetimeTz), (&timestamps, DataType::TimestampTz)]
    {
        assert_round_trips(results, wanted);
    }
    assert_eq!(texts(&datetimes)[0], "2026-12-28 10:00:00.123 -05:00");
    assert_eq!(texts(&timestamps)[0], "2026-12-28 10:00:00 -05:00");
    assert!(texts(&datetimes)[1].starts_with("2026-12-28 10:00:00.123 Asia/Seoul"));
    assert_ne!(datetimes[2].1, datetimes[3].1);
    assert_ne!(timestamps[2].1, timestamps[3].1);
    assert!(local.starts_with("[[Datetime {") && local.contains("hour: 10,"), "{local}");
    refused!(datetime, Text => String);
    refused!(timestamp, Text => String);
    #[cfg(feature = "chrono")]
    {
        refused!(datetime, diesel::sql_types::Timestamp => chrono::NaiveDateTime);
        refused!(timestamp, diesel::sql_types::Timestamp => chrono::NaiveDateTime);
    }
}

/// The server shows these in the time zone of the session.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn values_in_the_session_time_zone() {
    let mut datetime = Audit::new("dc_audit_datetimeltz", "DATETIMELTZ");
    let datetimes = datetime.round_trips(&["DATETIMELTZ'2026-12-28 10:00:00.123'"]);
    let mut timestamp = Audit::new("dc_audit_timestampltz", "TIMESTAMPLTZ");
    let timestamps = timestamp.round_trips(&["TIMESTAMPLTZ'2026-12-28 10:00:00'"]);
    for audit in [&mut datetime, &mut timestamp] {
        audit.client.execute("SET TIME ZONE '+00:00'", &[]).unwrap();
        audit.show("SELECT v FROM {t} WHERE id = 1", &[]);
    }

    assert_round_trips(&datetimes, DataType::DatetimeLtz);
    assert_round_trips(&timestamps, DataType::TimestampLtz);
    assert_eq!(texts(&datetimes), ["2026-12-28 10:00:00.123 +09:00"]);
    assert_eq!(texts(&timestamps), ["2026-12-28 10:00:00 +09:00"]);
    assert_eq!(datetime.read(1).1.to_string(), "2026-12-28 01:00:00.123 +00:00");
    assert_eq!(timestamp.read(1).1.to_string(), "2026-12-28 01:00:00 +00:00");
    refused!(datetime, Text => String);
    refused!(timestamp, Text => String);
    #[cfg(feature = "chrono")]
    {
        refused!(datetime, diesel::sql_types::Timestamp => chrono::NaiveDateTime);
        refused!(timestamp, diesel::sql_types::Timestamp => chrono::NaiveDateTime);
    }
}

/// The server changes text outside ASCII in a `JSON` column if the database has no UTF-8
/// locale (`docs/TYPES.md`). The databases in CI have none.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn json() {
    let mut audit = Audit::new("dc_audit_json", "JSON");
    let results = audit.round_trips(&[
        r#"'{"b": 1, "a": [true, null, "x"]}'"#,
        r#"'"한글"'"#,
        "'12345678901234567890'",
        "'123456789012345678901234567890'",
        "'[1.0, 0.1, 1e2]'",
        r#"'{"a": 1, "a": 2}'"#,
        "'null'",
        "NULL",
    ]);
    let invalid = audit.show("INSERT INTO {t} VALUES (201, ?)", &["{not json".into()]);
    let other_order = r#"{"a":[true,null,"x"],"b":1}"#;
    let filtered = audit.show("SELECT id FROM {t} WHERE v = ?", &[other_order.into()]);
    // A database without a UTF-8 locale counts bytes.
    let length = diesel::select(sql::<Integer>("CHAR_LENGTH('한')")).get_result(&mut connect());
    let utf8 = length == Ok(1);
    println!("audit | JSON | CHAR_LENGTH('한') | {length:?}");

    let values = texts(&results);
    // ASCII text is kept on every database. The broker does not name the type.
    assert_eq!(values[0], r#"{"b":1,"a":[true,null,"x"]}"#);
    assert_round_trips(&results[..1], DataType::String);
    assert_eq!(load!(audit, "v", Text => String).as_ref(), Ok(&values[0]));
    // Other text is kept only with a UTF-8 locale. Without one, the value that is read is not the
    // one that was written, and writing it back changes it again.
    if utf8 {
        assert_eq!(values[1], r#""한글""#);
        assert_round_trips(&results[1..2], DataType::String);
    } else {
        assert_eq!(length, Ok(3));
        assert_eq!(values[1], "\"\u{ed}??\u{ea}\u{b8}?\"");
        assert!(matches!(&results[1].2, Ok(again) if *again != results[1].1), "{results:?}");
    }
    // Numbers. The one with 30 digits loses some.
    let numbers = ["12345678901234567890", "1.2345678901234566e29", "[1.0,0.1,100.0]"];
    assert_eq!(values[2..5], numbers);
    assert_round_trips(&results[2..5], DataType::String);
    // The same key twice.
    assert_server_error(results[5].2.as_ref().unwrap_err(), -494);
    // The JSON value null is not NULL.
    assert_eq!((&results[6].1, &results[7].1), (&"null".into(), &Value::Null));
    assert_server_error(&invalid, -494);
    assert_eq!(filtered, "[]");
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn collections() {
    let mut set = Audit::new("dc_audit_set", "SET(INT)");
    let sets = set.round_trips(&["{3, 1, 2, 2}", "{}", "NULL"]);
    let mut multiset = Audit::new("dc_audit_multiset", "MULTISET(VARCHAR(5))");
    let multisets = multiset.round_trips(&["{'한', 'b', '한'}"]);
    let mut sequence = Audit::new("dc_audit_sequence", "SEQUENCE(NUMERIC(5,2))");
    let sequences = sequence.round_trips(&["{2.5, NULL, 1, 2.5}"]);
    let elements = set.show("SELECT e.x FROM {t} AS c, TABLE(c.v) AS e (x) WHERE c.id = 1", &[]);
    let text = set.show("SELECT CAST(v AS VARCHAR(20)) FROM {t} WHERE id = 1", &[]);

    assert_round_trips(&sets, DataType::Set);
    assert_eq!(texts(&sets)[1..], ["{}", "NULL"]);
    assert_eq!(elements, "[[Int(1)], [Int(2)], [Int(3)]]");
    assert_server_error(&text, -494);
    assert_round_trips(&multisets, DataType::Multiset);
    assert_round_trips(&sequences, DataType::Sequence);
    assert_eq!(sets[0].1, Collection::new(CollectionKind::Set, [1, 2, 3]).into());
    let Value::Collection(elements) = &multisets[0].1 else { panic!("{multisets:?}") };
    assert_eq!(elements.elements.len(), 3);
    assert_eq!(texts(&sequences), ["{2.50, NULL, 1.00, 2.50}"]);
    refused!(set, Text => String, Binary => Vec<u8>, Integer => i32);
    refused!(multiset, Text => String, Binary => Vec<u8>);
    refused!(sequence, Text => String, Binary => Vec<u8>);
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn enumeration() {
    let mut audit = Audit::new("dc_audit_enum", "ENUM('red', 'yellow', 'blue')");
    let results = audit.round_trips(&["'yellow'", "3", "'red'", "NULL"]);
    audit.show("SELECT id FROM {t} WHERE v = ? ORDER BY id", &["yellow".into()]);
    let ordered = audit.show("SELECT v FROM {t} WHERE id < 100 ORDER BY v", &[]);
    let less = audit.show("SELECT v FROM {t} WHERE v < ? AND id < 100", &["yellow".into()]);
    let unknown = audit.show("INSERT INTO {t} VALUES (201, ?)", &["green".into()]);
    audit.show("SELECT v FROM {t} WHERE id = 201", &[]);

    assert_round_trips(&results, DataType::Enum);
    assert_eq!(texts(&results), ["yellow", "blue", "red", "NULL"]);
    // Sorted by the place in the list, but compared with a bound text by the alphabet.
    let by_place = r#"[[Null], [String("red")], [String("yellow")], [String("blue")]]"#;
    assert_eq!(ordered, by_place);
    assert_eq!(less, r#"[[String("blue")], [String("red")]]"#);
    assert_server_error(&unknown, -181);
    refused!(audit, Text => String, SmallInt => i16);
    // The way around it.
    let text = load!(audit, "CAST(v AS VARCHAR(10))", Text => String);
    assert_eq!(text, Ok("yellow".to_owned()));
}

/// The driver returns where the content is, not the content.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn large_objects() {
    let mut blob = Audit::new("dc_audit_blob", "BLOB");
    let blobs = blob.round_trips(&["BIT_TO_BLOB(X'00ff80')", "NULL"]);
    let mut clob = Audit::new("dc_audit_clob", "CLOB");
    let clobs = clob.round_trips(&["CHAR_TO_CLOB('한글')", "NULL"]);
    // Binding a reference copies the content.
    blob.show("SELECT BLOB_TO_BIT(v) FROM {t} WHERE id = 101", &[]);
    clob.show("SELECT CLOB_TO_CHAR(v) FROM {t} WHERE id = 101", &[]);
    clob.show("SELECT v FROM {t} WHERE v = CHAR_TO_CLOB('한글')", &[]);

    for (results, wanted, kind) in
        [(&blobs, DataType::Blob, LobKind::Blob), (&clobs, DataType::Clob, LobKind::Clob)]
    {
        assert!(results.iter().all(|(column_type, _, _)| *column_type == wanted));
        assert!(matches!(&results[0].1, Value::Lob(lob) if lob.kind == kind), "{results:?}");
        assert!(matches!(&results[0].2, Ok(Value::Lob(lob)) if lob.kind == kind), "{results:?}");
        assert_eq!((&results[1].1, &results[1].2), (&Value::Null, &Ok(Value::Null)));
    }
    refused!(blob, Text => String, Binary => Vec<u8>);
    refused!(clob, Text => String, Binary => Vec<u8>);

    // The way around it, in both directions.
    assert_eq!(load!(blob, "BLOB_TO_BIT(v)", Binary => Vec<u8>), Ok(vec![0, 0xff, 0x80]));
    assert_eq!(load!(clob, "CLOB_TO_CHAR(v)", Text => String), Ok("한글".to_owned()));
    let conn = &mut connect();
    let write = |sql: &str| diesel::sql_query(sql.to_owned());
    write("INSERT INTO dc_audit_blob VALUES (2001, BIT_TO_BLOB(?))")
        .bind::<Binary, _>(vec![1_u8, 0, 2])
        .execute(conn)
        .unwrap();
    write("INSERT INTO dc_audit_clob VALUES (2001, CHAR_TO_CLOB(?))")
        .bind::<Text, _>("긴 글")
        .execute(conn)
        .unwrap();
    let bytes = sql::<Binary>("BLOB_TO_BIT(v) FROM dc_audit_blob WHERE id = 2001");
    assert_eq!(diesel::select(bytes).get_result(conn), Ok(vec![1_u8, 0, 2]));
    let text = sql::<Text>("CLOB_TO_CHAR(v) FROM dc_audit_clob WHERE id = 2001");
    assert_eq!(diesel::select(text).get_result(conn), Ok("긴 글".to_owned()));
}

/// Diesel writes text into a column of another type, because the server converts what is
/// bound. A table that declares `Text` for such a column can insert but not select.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn text_is_converted_on_write() {
    let columns = "id INT PRIMARY KEY, n NUMERIC(10,4), z DATETIMETZ, e ENUM('red', 'blue')";
    let _tables = Tables::create(&[("dc_audit_text", columns)]);
    diesel::table! {
        #[sql_name = "dc_audit_text"]
        audit_text (id) {
            id -> Integer,
            n -> Text,
            z -> Text,
            e -> Text,
        }
    }
    let conn = &mut connect();
    let values = (
        audit_text::id.eq(1),
        audit_text::n.eq("1.5"),
        audit_text::z.eq("2026-12-28 10:00:00.123 -05:00"),
        audit_text::e.eq("blue"),
    );
    assert_eq!(diesel::insert_into(audit_text::table).values(values).execute(conn), Ok(1));
    let same = "n = 1.5 AND z = DATETIMETZ'2026-12-28 10:00:00.123 -05:00' AND e = 'blue'";
    let found = audit_text::table.filter(sql::<diesel::sql_types::Bool>(same)).count();
    assert_eq!(found.get_result(conn), Ok(1_i64));
    let read = audit_text::table.select(audit_text::n).first::<String>(conn);
    assert!(matches!(read, Err(Error::DeserializationError(_))), "{read:?}");
}
