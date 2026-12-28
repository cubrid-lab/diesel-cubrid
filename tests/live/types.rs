use diesel::prelude::*;
use diesel::result::Error;
use diesel::sql_types::{BigInt, Binary, Integer, SmallInt, Text};

use crate::{Tables, connect};

diesel::table! {
    #[sql_name = "dc_types"]
    types (id) {
        id -> Integer,
        flag -> Nullable<Bool>,
        small -> Nullable<SmallInt>,
        int -> Nullable<Integer>,
        big -> Nullable<BigInt>,
        float -> Nullable<Float>,
        double -> Nullable<Double>,
        text -> Nullable<Text>,
        bytes -> Nullable<Binary>,
    }
}

type Row = (
    i32,
    Option<bool>,
    Option<i16>,
    Option<i32>,
    Option<i64>,
    Option<f32>,
    Option<f64>,
    Option<String>,
    Option<Vec<u8>>,
);

fn insert(conn: &mut diesel_cubrid::CubridConnection, row: &Row) {
    diesel::insert_into(types::table)
        .values((
            types::id.eq(row.0),
            types::flag.eq(row.1),
            types::small.eq(row.2),
            types::int.eq(row.3),
            types::big.eq(row.4),
            types::float.eq(row.5),
            types::double.eq(row.6),
            types::text.eq(&row.7),
            types::bytes.eq(&row.8),
        ))
        .execute(conn)
        .unwrap();
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn round_trips() {
    let columns = "id INT PRIMARY KEY, flag SMALLINT, small SMALLINT, `int` INT, big BIGINT, \
                   `float` FLOAT, `double` DOUBLE, text VARCHAR, bytes BIT VARYING";
    let _tables = Tables::create(&[("dc_types", columns)]);
    let conn = &mut connect();

    let null = (1, None, None, None, None, None, None, None, None);
    let low = (
        2,
        Some(false),
        Some(i16::MIN),
        Some(i32::MIN),
        Some(i64::MIN),
        Some(f32::MIN),
        Some(f64::MIN),
        Some(String::new()),
        Some(vec![0]),
    );
    let high = (
        3,
        Some(true),
        Some(i16::MAX),
        Some(i32::MAX),
        Some(i64::MAX),
        Some(f32::MAX),
        Some(f64::MAX),
        Some("한글 emoji 🎉".to_owned()),
        Some((0..=255).collect()),
    );
    let tiny = (
        4,
        Some(true),
        Some(0),
        Some(0),
        Some(0),
        Some(f32::MIN_POSITIVE),
        Some(f64::EPSILON),
        Some(" padded ".to_owned()),
        Some(vec![0xff; 5000]),
    );
    for row in [&null, &low, &high, &tiny] {
        insert(conn, row);
        let stored: Row = types::table.find(row.0).first(conn).unwrap();
        assert_eq!(&stored, row);
    }
    assert_eq!(
        types::table.filter(types::flag.eq(true)).select(types::id).order(types::id).load(conn),
        Ok(vec![3, 4])
    );
}

/// Every value is bound, so no text or byte sequence can change the statement.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn hostile_values_stay_values() {
    let columns = "id INT PRIMARY KEY, flag SMALLINT, small SMALLINT, `int` INT, big BIGINT, \
                   `float` FLOAT, `double` DOUBLE, text VARCHAR, bytes BIT VARYING";
    diesel::table! {
        #[sql_name = "dc_hostile"]
        hostile (id) {
            id -> Integer,
            text -> Nullable<Text>,
            bytes -> Nullable<Binary>,
        }
    }
    let _tables = Tables::create(&[("dc_hostile", columns)]);
    let conn = &mut connect();

    let long = "긴 값'\"\\`;--".repeat(20_000);
    let texts = [
        "'",
        "''",
        "\"",
        "`",
        "\\",
        "\\'",
        "a\\",
        "'; DROP TABLE dc_hostile; --",
        "' OR '1'='1",
        "/* */ -- ?",
        "?",
        "%_",
        "line\r\nbreak\ttab",
        "\u{1}\u{7f}",
        "e\u{301} vs é",
        "👩‍👩‍👧‍👦",
        "NULL",
        long.as_str(),
    ];
    for (id, text) in (1..).zip(texts) {
        let bytes = text.as_bytes();
        let row = (hostile::id.eq(id), hostile::text.eq(text), hostile::bytes.eq(bytes));
        assert_eq!(diesel::insert_into(hostile::table).values(row).execute(conn), Ok(1));
        let same_text = hostile::table.filter(hostile::text.eq(text));
        let same_bytes = hostile::table.filter(hostile::bytes.eq(bytes));
        let stored = (Some(text.to_owned()), Some(bytes.to_vec()));
        let columns = (hostile::text, hostile::bytes);
        assert_eq!(same_text.select(columns).load(conn), Ok(vec![stored.clone()]), "{id}");
        assert_eq!(same_bytes.select(columns).load(conn), Ok(vec![stored]), "{id}");
    }
    assert_eq!(hostile::table.count().get_result(conn), Ok(texts.len() as i64));
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn text_with_a_nul_character() {
    diesel::table! {
        #[sql_name = "dc_nul"]
        nul (id) {
            id -> Integer,
            text -> Text,
        }
    }
    let _tables = Tables::create(&[("dc_nul", "id INT PRIMARY KEY, text VARCHAR(20)")]);
    let conn = &mut connect();
    let row = (nul::id.eq(1), nul::text.eq("a\0b"));
    diesel::insert_into(nul::table).values(row).execute(conn).unwrap();
    assert_eq!(nul::table.select(nul::text).first(conn), Ok("a\0b".to_owned()));
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn empty_bytes_are_refused_instead_of_becoming_null() {
    diesel::table! {
        #[sql_name = "dc_empty_bytes"]
        empty_bytes (id) {
            id -> Integer,
            bytes -> Nullable<Binary>,
        }
    }
    let _tables = Tables::create(&[("dc_empty_bytes", "id INT PRIMARY KEY, bytes BIT VARYING")]);
    let conn = &mut connect();
    let row = (empty_bytes::id.eq(1), empty_bytes::bytes.eq(b"".as_slice()));
    let error = diesel::insert_into(empty_bytes::table).values(row).execute(conn).unwrap_err();
    assert!(matches!(error, Error::SerializationError(_)), "{error:?}");
    assert_eq!(empty_bytes::table.count().get_result(conn), Ok(0));
}

/// A column that does not hold the declared type is an error, not a guess.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn mismatched_types_are_errors() {
    use diesel::dsl::sql;
    let conn = &mut connect();
    fn fails<T: std::fmt::Debug>(result: QueryResult<T>) {
        assert!(matches!(result, Err(Error::DeserializationError(_))), "{result:?}");
    }
    fails(diesel::select(sql::<Integer>("'12'")).get_result::<i32>(conn));
    fails(diesel::select(sql::<Integer>("CAST(5 AS BIGINT)")).get_result::<i32>(conn));
    fails(diesel::select(sql::<SmallInt>("70000")).get_result::<i16>(conn));
    fails(diesel::select(sql::<BigInt>("1.5")).get_result::<i64>(conn));
    fails(diesel::select(sql::<Text>("CAST(1.5 AS NUMERIC(5, 2))")).get_result::<String>(conn));
    fails(diesel::select(sql::<Text>("CAST('a' AS ENUM ('a', 'b'))")).get_result::<String>(conn));
    fails(diesel::select(sql::<Binary>("SET {1, 2}")).get_result::<Vec<u8>>(conn));
    fails(diesel::select(sql::<Binary>("CHAR_TO_BLOB('a')")).get_result::<Vec<u8>>(conn));
    fails(diesel::select(sql::<diesel::sql_types::Bool>("2")).get_result::<bool>(conn));
    fails(diesel::select(sql::<Text>("NULL")).get_result::<String>(conn));
}

/// The broker announces JSON as a character type, so it reads as text, without a guarantee
/// about key order or spacing.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn json_reads_as_text() {
    diesel::table! {
        #[sql_name = "dc_json"]
        json (id) {
            id -> Integer,
            body -> Text,
        }
    }
    let _tables = Tables::create(&[("dc_json", "id INT PRIMARY KEY, body JSON")]);
    let conn = &mut connect();
    let row = (json::id.eq(1), json::body.eq(r#"{"a": "값"}"#));
    diesel::insert_into(json::table).values(row).execute(conn).unwrap();
    assert_eq!(json::table.select(json::body).first(conn), Ok(r#"{"a":"값"}"#.to_owned()));
}

/// `CONCAT` and `||` both return NULL when one side is NULL.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn concat_with_null() {
    use diesel::dsl::sql;
    use diesel::sql_types::Nullable;
    let conn = &mut connect();
    for expression in ["CONCAT('a', NULL)", "'a' || NULL"] {
        let value: Option<String> =
            diesel::select(sql::<Nullable<Text>>(expression)).get_result(conn).unwrap();
        assert_eq!(value, None, "{expression}");
    }
}

#[cfg(feature = "chrono")]
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn dates_and_times() {
    use chrono::{NaiveDate, NaiveTime};

    diesel::table! {
        #[sql_name = "dc_dates"]
        dates (id) {
            id -> Integer,
            d -> Nullable<Date>,
            t -> Nullable<Time>,
            dt -> Nullable<Timestamp>,
            ts -> Nullable<Timestamp>,
        }
    }
    let _tables = Tables::create(&[(
        "dc_dates",
        "id INT PRIMARY KEY, d DATE, t TIME, dt DATETIME, ts TIMESTAMP",
    )]);
    let conn = &mut connect();
    let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
    let time = |h, m, s, ms| NaiveTime::from_hms_milli_opt(h, m, s, ms).unwrap();
    let rows = [
        (1, None, None, None, None),
        (
            2,
            Some(day(1, 1, 1)),
            Some(time(0, 0, 0, 0)),
            Some(day(1, 1, 1).and_time(time(0, 0, 0, 1))),
            Some(day(2024, 2, 29).and_time(time(12, 0, 0, 0))),
        ),
        (
            3,
            Some(day(9999, 12, 31)),
            Some(time(23, 59, 59, 0)),
            Some(day(9999, 12, 31).and_time(time(23, 59, 59, 999))),
            Some(day(2026, 12, 28).and_time(time(23, 59, 59, 0))),
        ),
    ];
    for row in rows {
        let values = (
            dates::id.eq(row.0),
            dates::d.eq(row.1),
            dates::t.eq(row.2),
            dates::dt.eq(row.3),
            dates::ts.eq(row.4),
        );
        diesel::insert_into(dates::table).values(values).execute(conn).unwrap();
        assert_eq!(dates::table.find(row.0).first(conn), Ok(row));
    }
    assert_eq!(
        dates::table.filter(dates::dt.eq(rows[2].3)).select(dates::id).load(conn),
        Ok(vec![3])
    );

    // A value with a time zone would lose it.
    let zoned = "CAST('2026-12-28 10:00:00 AM Asia/Seoul' AS DATETIMETZ)";
    let zoned = diesel::select(diesel::dsl::sql::<diesel::sql_types::Timestamp>(zoned));
    let zoned = zoned.get_result::<chrono::NaiveDateTime>(conn);
    assert!(matches!(zoned, Err(Error::DeserializationError(_))), "{zoned:?}");

    // A TIME column has no fraction, so a fraction is refused.
    let fraction =
        diesel::insert_into(dates::table).values((dates::id.eq(4), dates::t.eq(time(1, 2, 3, 4))));
    assert!(matches!(fraction.execute(conn), Err(Error::SerializationError(_))));
}

/// A bound value that stands alone in a select list has no type on the server. The driver
/// returns it undecoded, and this crate reports that instead of guessing.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn a_bare_bound_value_in_a_select_list_is_an_error() {
    use diesel::IntoSql;
    let conn = &mut connect();
    let bare = diesel::select(7.into_sql::<Integer>()).get_result::<i32>(conn);
    assert!(matches!(bare, Err(Error::DeserializationError(_))), "{bare:?}");
    let compared = diesel::select(7.into_sql::<Integer>().eq(7)).get_result::<bool>(conn);
    assert_eq!(compared, Ok(true));
}
