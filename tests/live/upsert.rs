//! What CUBRID offers in place of `ON CONFLICT` (`docs/UPSERT.md`).
//!
//! Row counts and other results that the page quotes are also printed, on lines that start
//! with `upsert |`.

use diesel::prelude::*;
use diesel::result::{DatabaseErrorKind, Error};
use diesel::sql_types::Integer;
use diesel_cubrid::CubridConnection;

use crate::{Tables, connect};

/// Each test has its own table with two unique keys.
macro_rules! stock {
    ($name:literal) => {
        diesel::table! {
            #[sql_name = $name]
            stock (id) {
                id -> Integer,
                code -> Nullable<Integer>,
                n -> Nullable<Integer>,
            }
        }
        #[allow(dead_code)]
        fn rows(conn: &mut CubridConnection) -> Vec<(i32, Option<i32>, Option<i32>)> {
            stock::table.order(stock::id).load(conn).unwrap()
        }
        let columns = "id INT AUTO_INCREMENT PRIMARY KEY, code INT UNIQUE, n INT DEFAULT 7";
        let _tables = Tables::create(&[($name, columns)]);
    };
}

/// Runs a statement with integers bound in place of its question marks.
fn run(conn: &mut CubridConnection, sql: &str, binds: &[i32]) -> QueryResult<usize> {
    let mut query = diesel::sql_query(sql.to_owned()).into_boxed::<diesel_cubrid::Cubrid>();
    for bind in binds {
        query = query.bind::<Integer, _>(*bind);
    }
    let count = query.execute(conn);
    println!("upsert | {sql} | {binds:?} | {count:?}");
    count
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn on_duplicate_key_update() {
    stock!("dc_upsert");
    let conn = &mut connect();
    let upsert = "INSERT INTO dc_upsert (id, code, n) VALUES (?, ?, ?) \
                  ON DUPLICATE KEY UPDATE n = ?";
    assert_eq!(run(conn, upsert, &[1, 10, 100, 100]), Ok(1));
    assert_eq!(run(conn, upsert, &[1, 10, 101, 101]), Ok(2));
    assert_eq!(rows(conn), [(1, Some(10), Some(101))]);

    // The new row collides on `code` only. The row that has it changes, although its `id` is
    // another one.
    assert_eq!(run(conn, upsert, &[2, 10, 102, 102]), Ok(2));
    assert_eq!(rows(conn), [(1, Some(10), Some(102))]);

    // The new row collides with two rows. Only one of them changes.
    assert_eq!(run(conn, upsert, &[2, 20, 200, 200]), Ok(1));
    assert_eq!(run(conn, upsert, &[1, 20, 300, 300]), Ok(2));
    let stored = rows(conn);
    println!("upsert | after a row that collides with rows 1 and 2 | {stored:?}");
    assert_eq!(stored.iter().filter(|row| row.2 == Some(300)).count(), 1);
    assert_eq!(stored.len(), 2);

    // NULL never collides.
    let null = "INSERT INTO dc_upsert (id, code, n) VALUES (?, NULL, 0) \
                ON DUPLICATE KEY UPDATE n = 1";
    for id in [3, 4] {
        assert_eq!(run(conn, null, &[id]), Ok(1));
    }

    // An expression sees the stored row.
    let add = "INSERT INTO dc_upsert (id) VALUES (?) ON DUPLICATE KEY UPDATE n = n + ?";
    assert_eq!(run(conn, add, &[3, 5]), Ok(2));
    assert_eq!(rows(conn)[2..], [(3, None, Some(5)), (4, None, Some(0))]);

    // Several rows in one statement.
    let several = "INSERT INTO dc_upsert (id, n) VALUES (3, 0), (5, 0) \
                   ON DUPLICATE KEY UPDATE n = 50";
    assert_eq!(run(conn, several, &[]), Ok(3));
    assert_eq!(rows(conn)[2..], [(3, None, Some(50)), (4, None, Some(0)), (5, None, Some(0))]);
}

/// The update can break another unique key. That is an ordinary error.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn an_update_can_fail_on_another_key() {
    stock!("dc_upsert_fails");
    let conn = &mut connect();
    run(conn, "INSERT INTO dc_upsert_fails VALUES (1, 10, 0), (2, 20, 0)", &[]).unwrap();
    let sql = "INSERT INTO dc_upsert_fails (id) VALUES (1) ON DUPLICATE KEY UPDATE code = 20";
    let result = run(conn, sql, &[]);
    assert!(
        matches!(result, Err(Error::DatabaseError(DatabaseErrorKind::UniqueViolation, _))),
        "{result:?}"
    );
    assert_eq!(rows(conn), [(1, Some(10), Some(0)), (2, Some(20), Some(0))]);
}

/// The update cannot name the values of the new row, so they have to be written twice.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn the_new_row_has_no_name() {
    stock!("dc_upsert_names");
    let conn = &mut connect();
    let insert = "INSERT INTO dc_upsert_names (id, n) VALUES (1, 5)";
    for sql in [
        format!("{insert} ON DUPLICATE KEY UPDATE n = VALUES(n)"),
        format!("{insert} AS new ON DUPLICATE KEY UPDATE n = new.n"),
        format!("{insert} ON DUPLICATE KEY UPDATE n = excluded.n"),
    ] {
        let error = run(conn, &sql, &[]).unwrap_err().to_string();
        assert!(error.contains("(CUBRID error -"), "{error}");
    }
    assert_eq!(rows(conn), []);
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn doing_nothing_on_a_collision() {
    stock!("dc_upsert_nothing");
    let conn = &mut connect();
    let sql = "INSERT INTO dc_upsert_nothing (id, n) VALUES (?, ?) \
               ON DUPLICATE KEY UPDATE id = id";
    let inserted = run(conn, sql, &[1, 1]);
    let skipped = run(conn, sql, &[1, 2]);
    assert_eq!(rows(conn), [(1, None, Some(1))]);
    assert_eq!((inserted, skipped), (Ok(1), Ok(2)));
}

/// `REPLACE` deletes the old row, so a column that is not named gets its default again.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn replace() {
    stock!("dc_upsert_replace");
    let conn = &mut connect();
    run(conn, "INSERT INTO dc_upsert_replace VALUES (1, 10, 100), (2, 20, 200)", &[]).unwrap();
    let sql = "REPLACE INTO dc_upsert_replace (id, code) VALUES (?, ?)";
    assert_eq!(run(conn, sql, &[3, 30]), Ok(1));
    assert_eq!(run(conn, sql, &[1, 11]), Ok(2));
    assert_eq!(
        rows(conn),
        [(1, Some(11), Some(7)), (2, Some(20), Some(200)), (3, Some(30), Some(7))]
    );
    // One new row takes the place of two old ones.
    assert_eq!(run(conn, sql, &[1, 20]), Ok(3));
    assert_eq!(rows(conn), [(1, Some(20), Some(7)), (3, Some(30), Some(7))]);
}

/// `MERGE` names the columns that decide, and the values of the new row.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn merge() {
    stock!("dc_upsert_merge");
    let conn = &mut connect();
    let sql = "MERGE INTO dc_upsert_merge t \
               USING (SELECT CAST(? AS INT) AS id, CAST(? AS INT) AS code, CAST(? AS INT) AS n) s \
               ON (t.id = s.id) \
               WHEN MATCHED THEN UPDATE SET t.n = s.n \
               WHEN NOT MATCHED THEN INSERT (id, code, n) VALUES (s.id, s.code, s.n)";
    let inserted = run(conn, sql, &[1, 10, 100]);
    let updated = run(conn, sql, &[1, 10, 101]);
    assert_eq!(rows(conn), [(1, Some(10), Some(101))]);

    // A collision on another key is an error, not an update of the wrong row.
    let result = run(conn, sql, &[2, 10, 102]);
    assert!(
        matches!(result, Err(Error::DatabaseError(DatabaseErrorKind::UniqueViolation, _))),
        "{result:?}"
    );
    assert_eq!(rows(conn), [(1, Some(10), Some(101))]);
    assert_eq!((inserted, updated), (Ok(1), Ok(1)));
}

/// After the statement updated a row, `last_insert_id` returns a key that no row has.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn generated_keys() {
    stock!("dc_upsert_keys");
    let conn = &mut connect();
    let sql = "INSERT INTO dc_upsert_keys (code, n) VALUES (?, 0) \
               ON DUPLICATE KEY UPDATE n = n + 1";
    let mut answers = Vec::new();
    for code in [10, 20, 10, 30] {
        let count = run(conn, sql, &[code]);
        let key = conn.last_insert_id();
        println!("upsert | last_insert_id | {key:?}");
        answers.push((count, key));
    }
    let stored = rows(conn);
    println!("upsert | rows | {stored:?}");
    // The third statement updated row 1. It used up key 3.
    let wanted = [(1, 1), (1, 2), (2, 3), (1, 4)];
    assert_eq!(answers, wanted.map(|(count, key)| (Ok(count), Ok(Some(key)))));
    assert_eq!(stored, [(1, Some(10), Some(1)), (2, Some(20), Some(0)), (4, Some(30), Some(0))]);
}
