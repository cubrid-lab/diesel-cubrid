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
    let row = (json::id.eq(1), json::body.eq(r#"{"a": 1}"#));
    diesel::insert_into(json::table).values(row).execute(conn).unwrap();
    assert_eq!(json::table.select(json::body).first(conn), Ok(r#"{"a":1}"#.to_owned()));
}

/// The server pads a `CHAR(n)` value with spaces and ignores them in a comparison.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn char_columns_are_padded() {
    diesel::table! {
        #[sql_name = "dc_char"]
        chars (id) {
            id -> Integer,
            code -> Nullable<Text>,
        }
    }
    let _tables = Tables::create(&[("dc_char", "id INT PRIMARY KEY, code CHAR(5)")]);
    let conn = &mut connect();
    let rows = vec![
        (chars::id.eq(1), chars::code.eq(Some("ab"))),
        (chars::id.eq(2), chars::code.eq(None)),
    ];
    diesel::insert_into(chars::table).values(rows).execute(conn).unwrap();
    let codes = chars::table.order(chars::id).select(chars::code);
    assert_eq!(codes.load(conn), Ok(vec![Some("ab   ".to_owned()), None]));
    let found = chars::table.filter(chars::code.eq("ab")).select(chars::id);
    assert_eq!(found.load(conn), Ok(vec![1]));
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

    // The first and the last second of a TIMESTAMP column, in UTC.
    diesel::sql_query("SET TIME ZONE '+00:00'").execute(conn).unwrap();
    let first = day(1970, 1, 1).and_time(time(0, 0, 1, 0));
    let last = day(2038, 1, 19).and_time(time(3, 14, 7, 0));
    for (id, ts) in [(4, first), (5, last)] {
        let row = (dates::id.eq(id), dates::ts.eq(ts));
        diesel::insert_into(dates::table).values(row).execute(conn).unwrap();
        assert_eq!(dates::table.find(id).select(dates::ts).first(conn), Ok(Some(ts)));
    }

    // A value with a time zone would lose it.
    let zoned = "CAST('2026-12-28 10:00:00 AM Asia/Seoul' AS DATETIMETZ)";
    let zoned = diesel::select(diesel::dsl::sql::<diesel::sql_types::Timestamp>(zoned));
    let zoned = zoned.get_result::<chrono::NaiveDateTime>(conn);
    assert!(matches!(zoned, Err(Error::DeserializationError(_))), "{zoned:?}");

    // A TIME column has no fraction, so a fraction is refused.
    let fraction =
        diesel::insert_into(dates::table).values((dates::id.eq(6), dates::t.eq(time(1, 2, 3, 4))));
    assert!(matches!(fraction.execute(conn), Err(Error::SerializationError(_))));
}

/// An expression whose type depends on a bound value has no column type on the server. Each
/// value brings its own type instead.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn expressions_with_bound_values() {
    use diesel::IntoSql;
    use diesel::dsl::{case_when, max, min, sql, sum};
    use diesel::sql_types::{Bool, Nullable};

    diesel::table! {
        #[sql_name = "dc_expressions"]
        e (id) {
            id -> Integer,
            small -> SmallInt,
            big -> BigInt,
            float -> Float,
            double -> Double,
            int -> Nullable<Integer>,
            text -> Nullable<Text>,
            bytes -> Nullable<Binary>,
        }
    }
    let columns = "id INT PRIMARY KEY, small SMALLINT, big BIGINT, `float` FLOAT, \
                   `double` DOUBLE, `int` INT, text VARCHAR(9), bytes BIT VARYING";
    let _tables = Tables::create(&[("dc_expressions", columns)]);
    let conn = &mut connect();
    diesel::insert_into(e::table)
        .values(vec![
            (
                e::id.eq(1),
                e::small.eq(10),
                e::big.eq(i64::MAX - 1),
                e::float.eq(1.5),
                e::double.eq(2.5),
                e::int.eq(None),
                e::text.eq(None),
                e::bytes.eq(None),
            ),
            (
                e::id.eq(2),
                e::small.eq(20),
                e::big.eq(-1),
                e::float.eq(0.5),
                e::double.eq(0.5),
                e::int.eq(Some(7)),
                e::text.eq(Some("한")),
                e::bytes.eq(Some(&[1_u8, 0][..])),
            ),
        ])
        .execute(conn)
        .unwrap();

    // The column behind the expression shows that nothing was shifted.
    let sorted = || e::table.order(e::id);
    assert_eq!(sorted().select((e::id + 1, e::id)).load(conn), Ok(vec![(2, 1), (3, 2)]));
    assert_eq!(sorted().select(e::id - 3).load(conn), Ok(vec![-2, -1]));
    assert_eq!(sorted().select(e::id * 3).load(conn), Ok(vec![3, 6]));
    assert_eq!(sorted().select(e::small / 3_i16).load(conn), Ok(vec![3_i16, 6]));
    assert_eq!(sorted().select(e::big + 1_i64).load(conn), Ok(vec![i64::MAX, 0]));
    assert_eq!(sorted().select(e::float + 1_f32).load(conn), Ok(vec![2.5_f32, 1.5]));
    assert_eq!(sorted().select(e::double * 2_f64).load(conn), Ok(vec![5_f64, 1.0]));
    assert_eq!(sorted().select(e::int + 1).load(conn), Ok(vec![None, Some(8)]));

    let none = || e::table.filter(e::id.gt(9));
    assert_eq!(e::table.select(sum(e::id * 2)).get_result(conn), Ok(Some(6_i64)));
    assert_eq!(e::table.select(sum(e::int * 2)).get_result(conn), Ok(Some(14_i64)));
    assert_eq!(none().select(sum(e::id * 2)).get_result(conn), Ok(None::<i64>));
    assert_eq!(e::table.select(max(e::id + 1)).get_result(conn), Ok(Some(3)));
    assert_eq!(none().select(max(e::id + 1)).get_result(conn), Ok(None::<i32>));
    assert_eq!(e::table.select(min(e::int + 1)).get_result(conn), Ok(Some(8)));

    let or_zero = sql::<Integer>("COALESCE(`int`, ").bind::<Integer, _>(0).sql(")");
    assert_eq!(sorted().select(or_zero).load(conn), Ok(vec![0, 7]));
    let or_x = sql::<Text>("COALESCE(text, ").bind::<Text, _>("x").sql(")");
    assert_eq!(sorted().select(or_x).load(conn), Ok(vec!["x".to_owned(), "한".to_owned()]));
    let or_empty = sql::<Text>("COALESCE(text, ").bind::<Text, _>("").sql(")");
    assert_eq!(sorted().select(or_empty).load(conn), Ok(vec![String::new(), "한".to_owned()]));
    let or_byte = sql::<Binary>("COALESCE(bytes, ").bind::<Binary, _>(vec![2_u8]).sql(")");
    assert_eq!(sorted().select(or_byte).load(conn), Ok(vec![vec![2_u8], vec![1, 0]]));
    let or_null = sql::<Nullable<Integer>>("COALESCE(`int`, ");
    let or_null = or_null.bind::<Nullable<Integer>, _>(None::<i32>).sql(")");
    assert_eq!(sorted().select(or_null).load(conn), Ok(vec![None, Some(7)]));

    // A bound value on its own.
    let bare = (7.into_sql::<Integer>(), "한".into_sql::<Text>(), true.into_sql::<Bool>());
    assert_eq!(diesel::select(bare).get_result(conn), Ok((7, "한".to_owned(), true)));
    assert_eq!(diesel::select(7.into_sql::<Integer>().eq(7)).get_result(conn), Ok(true));
    let null = None::<i32>.into_sql::<Nullable<Integer>>();
    assert_eq!(diesel::select(null).get_result(conn), Ok(None::<i32>));

    // Still checked against the declared type. The server turns the numbers of a CASE that
    // has a bound branch into text.
    fn fails<T: std::fmt::Debug>(result: QueryResult<T>) {
        assert!(matches!(result, Err(Error::DeserializationError(_))), "{result:?}");
    }
    fails(sorted().select(sql::<SmallInt>("id + ").bind::<Integer, _>(1)).load::<i16>(conn));
    fails(sorted().select(sql::<Text>("id + ").bind::<Integer, _>(1)).load::<String>(conn));
    let bound_branch = case_when(e::id.eq(1), e::id).otherwise(6);
    fails(sorted().select(bound_branch).load::<i32>(conn));
    let literals = case_when(e::id.eq(1), sql::<Integer>("5")).otherwise(sql::<Integer>("6"));
    assert_eq!(sorted().select(literals).load(conn), Ok(vec![5, 6]));
    let literal_branch = case_when(e::id.eq(1), e::id).otherwise(sql::<Integer>("6"));
    assert_eq!(sorted().select(literal_branch).load(conn), Ok(vec![1, 6]));

    // The driver does not tell a NUMERIC value of such an expression from text.
    let numeric = sql::<Text>("CAST(1.25 AS NUMERIC(5, 2)) + ").bind::<Integer, _>(1);
    assert_eq!(diesel::select(numeric).get_result(conn), Ok("2.25".to_owned()));
}

/// The server adds up in the type of the column, while Diesel promises a `BigInt`.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn a_sum_overflows_in_the_type_of_the_column() {
    use diesel::dsl::{sql, sum};
    use diesel::sql_types::Nullable;

    diesel::table! {
        #[sql_name = "dc_sums"]
        sums (id) {
            id -> Integer,
            small -> SmallInt,
            int -> Integer,
        }
    }
    let _tables = Tables::create(&[("dc_sums", "id INT PRIMARY KEY, small SMALLINT, `int` INT")]);
    let conn = &mut connect();
    let row = |id| (sums::id.eq(id), sums::small.eq(30_000), sums::int.eq(2_000_000_000));
    diesel::insert_into(sums::table).values(vec![row(1), row(2)]).execute(conn).unwrap();

    let results: [QueryResult<Option<i64>>; 2] = [
        sums::table.select(sum(sums::small)).get_result(conn),
        sums::table.select(sum(sums::int)).get_result(conn),
    ];
    for result in results {
        assert!(result.unwrap_err().to_string().ends_with("(CUBRID error -458)"));
    }
    for (column, total) in [("small", 60_000_i64), ("`int`", 4_000_000_000)] {
        let wide = sql::<Nullable<BigInt>>(&format!("SUM(CAST({column} AS BIGINT))"));
        assert_eq!(sums::table.select(wide).get_result(conn), Ok(Some(total)));
    }
}
