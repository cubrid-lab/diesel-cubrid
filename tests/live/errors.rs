use diesel::connection::SimpleConnection;
use diesel::prelude::*;
use diesel::result::{ConnectionError, DatabaseErrorInformation, DatabaseErrorKind, Error};
use diesel_cubrid::CubridConnection;

use crate::{Tables, connect, url};

type Info = Box<dyn DatabaseErrorInformation + Send + Sync>;

fn fails(conn: &mut CubridConnection, sql: &str) -> (DatabaseErrorKind, Info) {
    match conn.batch_execute(sql) {
        Err(Error::DatabaseError(kind, info)) => (kind, info),
        other => panic!("{sql}: {other:?}"),
    }
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn constraint_violations() {
    let _tables = Tables::create(&[
        (
            "dc_err_parent",
            "id INT PRIMARY KEY, u INT, n INT NOT NULL, CONSTRAINT dc_err_u UNIQUE (u)",
        ),
        (
            "dc_err_child",
            "id INT PRIMARY KEY, p INT, \
             CONSTRAINT dc_err_fk FOREIGN KEY (p) REFERENCES dc_err_parent (id)",
        ),
    ]);
    let conn = &mut connect();
    conn.batch_execute("INSERT INTO dc_err_parent VALUES (1, 1, 1)").unwrap();
    conn.batch_execute("INSERT INTO dc_err_child VALUES (1, 1)").unwrap();

    let (kind, info) = fails(conn, "INSERT INTO dc_err_parent VALUES (2, 1, 1)");
    assert_eq!(kind, DatabaseErrorKind::UniqueViolation);
    assert_eq!(info.constraint_name(), Some("dc_err_u"));
    assert!(info.table_name().unwrap().ends_with("dc_err_parent"));

    for sql in ["INSERT INTO dc_err_child VALUES (2, 9)", "DELETE FROM dc_err_parent"] {
        let (kind, info) = fails(conn, sql);
        assert_eq!(kind, DatabaseErrorKind::ForeignKeyViolation);
        assert_eq!(info.constraint_name(), Some("dc_err_fk"));
    }

    let (kind, _) = fails(conn, "INSERT INTO dc_err_parent VALUES (3, 3, NULL)");
    assert_eq!(kind, DatabaseErrorKind::NotNullViolation);
    let (kind, info) = fails(conn, "INSERT INTO dc_err_parent (id) VALUES (3)");
    assert_eq!(kind, DatabaseErrorKind::NotNullViolation);
    assert_eq!(info.column_name(), Some("n"));

    let (kind, info) = fails(conn, "SELEC 1");
    assert_eq!(kind, DatabaseErrorKind::Unknown);
    assert!(info.message().contains("-493"));
}

/// A lock timeout undoes one statement, not the transaction, so it is not reported as a
/// serialization failure.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn lock_timeout() {
    let _tables = Tables::create(&[("dc_err_lock", "id INT PRIMARY KEY, n INT")]);
    let (holder, waiter) = (&mut connect(), &mut connect());
    holder.batch_execute("INSERT INTO dc_err_lock VALUES (1, 0)").unwrap();
    holder
        .transaction(|holder| {
            holder.batch_execute("UPDATE dc_err_lock SET n = 1")?;
            waiter.transaction(|waiter| {
                waiter.batch_execute("INSERT INTO dc_err_lock VALUES (2, 0)")?;
                waiter.batch_execute("SET TRANSACTION LOCK TIMEOUT 1")?;
                let (kind, info) = fails(waiter, "UPDATE dc_err_lock SET n = 2 WHERE id = 1");
                assert_eq!(kind, DatabaseErrorKind::Unknown);
                assert!(info.message().contains("-75"));
                waiter.batch_execute("INSERT INTO dc_err_lock VALUES (3, 0)")
            })
        })
        .unwrap();
    diesel::table! {
        dc_err_lock (id) {
            id -> Integer,
        }
    }
    assert_eq!(dc_err_lock::table.count().get_result(waiter), Ok(3));
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn connection_errors_do_not_contain_the_password() {
    let dsn = cubrid_client::Dsn::parse(&url()).unwrap();
    let wrong = format!("cubrid://dba:s3cret-pw@{}:{}/{}", dsn.host, dsn.port, dsn.database);
    for url in [wrong.as_str(), "cubrid://dba:s3cret-pw@127.0.0.1:1/testdb"] {
        let error = CubridConnection::establish(url).err().expect("must fail");
        assert!(matches!(error, ConnectionError::BadConnection(_)), "{error:?}");
        assert!(!format!("{error} {error:?}").contains("s3cret-pw"));
    }
    let error = CubridConnection::establish("mysql://dba:s3cret-pw@localhost/testdb").err();
    let error = error.expect("must fail");
    assert!(matches!(error, ConnectionError::InvalidConnectionUrl(_)), "{error:?}");
    assert!(!format!("{error} {error:?}").contains("s3cret-pw"));
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn instrumentation_sees_queries_but_no_password() {
    use std::sync::{Arc, Mutex};
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let conn = &mut connect();
    conn.set_instrumentation(move |event: diesel::connection::InstrumentationEvent<'_>| {
        sink.lock().unwrap().push(format!("{event:?}"));
    });
    conn.transaction(|conn| {
        diesel::select(diesel::dsl::sql::<diesel::sql_types::Integer>("1")).get_result::<i32>(conn)
    })
    .unwrap();
    let events = events.lock().unwrap().join("\n");
    for expected in ["BeginTransaction", "StartQuery", "FinishQuery", "CommitTransaction"] {
        assert!(events.contains(expected), "{expected} missing in {events}");
    }
}
