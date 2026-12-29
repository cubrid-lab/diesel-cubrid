use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::mpsc;
use std::time::Duration;

use diesel::connection::{LoadConnection, SimpleConnection, TransactionManager};
use diesel::deserialize::FromSql;
use diesel::prelude::*;
use diesel::result::{DatabaseErrorKind, Error};
use diesel::row::Row;
use diesel::sql_types::{Integer, Text};
use diesel_cubrid::{Cubrid, CubridConnection, CubridTransactionManager};

use crate::{Tables, connect, url};

/// Each test has its own table, so the tests can run at the same time.
macro_rules! items {
    ($name:literal) => {
        diesel::table! {
            #[sql_name = $name]
            items (id) {
                id -> Integer,
                n -> Integer,
            }
        }
        #[allow(dead_code)]
        fn add(conn: &mut CubridConnection, id: i32) -> QueryResult<usize> {
            diesel::insert_into(items::table)
                .values((items::id.eq(id), items::n.eq(0)))
                .execute(conn)
        }
        #[allow(dead_code)]
        fn ids(conn: &mut CubridConnection) -> Vec<i32> {
            items::table.select(items::id).order(items::id).load(conn).unwrap()
        }
        let _tables = Tables::create(&[($name, "id INT PRIMARY KEY, n INT NOT NULL")]);
    };
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn another_session_sees_work_only_after_commit() {
    items!("dc_tx_visible");
    let (writer, reader) = (&mut connect(), &mut connect());
    println!("isolation level: {}", isolation_level(writer));

    writer
        .transaction(|writer| {
            add(writer, 1)?;
            assert_eq!(ids(writer), [1]);
            assert_eq!(ids(reader), []);
            QueryResult::Ok(())
        })
        .unwrap();
    assert_eq!(ids(reader), [1]);

    let undone = writer.transaction(|writer| {
        add(writer, 2)?;
        assert_eq!(ids(reader), [1]);
        Err::<(), _>(Error::RollbackTransaction)
    });
    assert_eq!(undone, Err(Error::RollbackTransaction));
    assert_eq!(ids(reader), [1]);

    // Autocommit is back on after both.
    add(writer, 3).unwrap();
    assert_eq!(ids(reader), [1, 3]);
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn nested_transactions() {
    items!("dc_tx_nested");
    let (conn, reader) = (&mut connect(), &mut connect());
    let fail = || Err::<(), _>(Error::RollbackTransaction);

    conn.transaction(|conn| {
        add(conn, 1)?;
        // Undone.
        let inner = conn.transaction(|conn| {
            add(conn, 2)?;
            fail()
        });
        assert_eq!(inner, Err(Error::RollbackTransaction));
        assert_eq!(ids(conn), [1]);
        // Kept, although nothing is sent for it.
        conn.transaction(|conn| add(conn, 3))?;
        // The same savepoint name again. Its rollback must not reach the kept insert.
        let inner = conn.transaction(|conn| {
            add(conn, 4)?;
            conn.transaction(|conn| add(conn, 5))?;
            fail()
        });
        assert_eq!(inner, Err(Error::RollbackTransaction));
        assert_eq!(ids(conn), [1, 3]);
        assert_eq!(ids(reader), []);
        QueryResult::Ok(())
    })
    .unwrap();
    assert_eq!(ids(reader), [1, 3]);

    // An outer rollback also undoes a committed inner transaction.
    let outer = conn.transaction(|conn| {
        conn.transaction(|conn| add(conn, 6))?;
        fail()
    });
    assert_eq!(outer, Err(Error::RollbackTransaction));
    assert_eq!(ids(reader), [1, 3]);
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn a_failed_statement_does_not_end_the_transaction() {
    items!("dc_tx_failed_statement");
    let conn = &mut connect();
    conn.transaction(|conn| {
        add(conn, 1)?;
        assert!(matches!(
            add(conn, 1),
            Err(Error::DatabaseError(DatabaseErrorKind::UniqueViolation, _))
        ));
        add(conn, 2)
    })
    .unwrap();
    assert_eq!(ids(conn), [1, 2]);
}

/// The server rolls back one of two deadlocked transactions. Statements that follow in that
/// transaction would run in a new one, so the connection refuses them.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn a_deadlock_ends_the_whole_transaction() {
    items!("dc_tx_deadlock");
    let conn = &mut connect();
    for id in 1..=2 {
        add(conn, id).unwrap();
    }

    fn worker(
        [first, second, new_id]: [i32; 3],
        own: mpsc::Sender<()>,
        other: mpsc::Receiver<()>,
    ) -> (QueryResult<()>, CubridConnection) {
        let mut conn = connect();
        let set = |conn: &mut _, id: i32| {
            diesel::update(items::table.find(id)).set(items::n.eq(items::n + 1)).execute(conn)
        };
        let result = conn.transaction(|conn| {
            add(conn, new_id)?;
            let inner = conn.transaction(|conn| {
                set(conn, first)?;
                own.send(()).unwrap();
                other.recv_timeout(Duration::from_secs(20)).unwrap();
                set(conn, second)
            });
            if let Err(error) = inner {
                assert!(
                    matches!(
                        error,
                        Error::DatabaseError(DatabaseErrorKind::SerializationFailure, _)
                    ),
                    "{error:?}"
                );
                // Ignoring the error must not let later work through.
                assert!(matches!(
                    add(conn, new_id + 100),
                    Err(Error::TransactionRolledBackByDatabase)
                ));
            }
            QueryResult::Ok(())
        });
        (result, conn)
    }
    let (to_b, from_a) = mpsc::channel();
    let (to_a, from_b) = mpsc::channel();
    let a = std::thread::spawn(move || worker([1, 2, 10], to_b, from_b));
    let b = std::thread::spawn(move || worker([2, 1, 20], to_a, from_a));
    let results = [a.join().unwrap(), b.join().unwrap()];

    let (won, mut lost): (Vec<_>, Vec<_>) = results.into_iter().partition(|r| r.0.is_ok());
    assert_eq!((won.len(), lost.len()), (1, 1));
    assert!(matches!(lost[0].0, Err(Error::TransactionRolledBackByDatabase)), "{:?}", lost[0].0);
    let left = ids(conn);
    assert!(left == [1, 2, 10] || left == [1, 2, 20], "{left:?}");
    // The session itself survives, back in autocommit mode.
    add(&mut lost[0].1, 30).unwrap();
    assert!(ids(conn).contains(&30));
}

/// The one value of a statement that Diesel cannot build.
fn value<ST, T: FromSql<ST, Cubrid>>(conn: &mut CubridConnection, statement: &str) -> T {
    let mut rows = conn.load(diesel::sql_query(statement)).unwrap();
    rows.next().unwrap().unwrap().get_value(0).unwrap()
}

fn isolation_level(conn: &mut CubridConnection) -> String {
    value::<Text, _>(conn, "GET TRANSACTION ISOLATION LEVEL")
}

/// Before cubrid-rs#119 the driver lost the value, and the work of a `CALL` outside a
/// transaction was rolled back when the connection closed before its next statement.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn a_call_returns_its_value_and_is_committed() {
    struct User;
    impl Drop for User {
        fn drop(&mut self) {
            let dropped = connect().batch_execute("DROP USER dc_tx_call");
            if !std::thread::panicking() {
                dropped.expect("drop user");
            }
        }
    }
    let mut conn = connect();
    assert_eq!(value::<Integer, i32>(&mut conn, "EVALUATE 1 + 1"), 2);

    // A write that needs no stored procedure.
    conn.batch_execute("CALL add_user('dc_tx_call', '') ON CLASS db_user").unwrap();
    let _user = User;
    drop(conn);
    let users = "SELECT CAST(COUNT(*) AS INT) FROM db_user WHERE name = 'DC_TX_CALL'";
    assert_eq!(value::<Integer, i32>(&mut connect(), users), 1);
}

/// Forwards connections to the broker until it is told to cut the oldest one.
pub struct Cable {
    port: u16,
    ends: mpsc::Receiver<[TcpStream; 2]>,
}

impl Cable {
    pub fn new() -> Self {
        let dsn = cubrid_client::Dsn::parse(&url()).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (send, ends) = mpsc::channel();
        std::thread::spawn(move || {
            for near in listener.incoming() {
                let near = near.unwrap();
                let far = TcpStream::connect((dsn.host.as_str(), dsn.port)).unwrap();
                let ends = [near.try_clone().unwrap(), far.try_clone().unwrap()];
                if send.send(ends).is_err() {
                    return;
                }
                let back = (far.try_clone().unwrap(), near.try_clone().unwrap());
                for (mut from, mut to) in [(near, far), back] {
                    std::thread::spawn(move || std::io::copy(&mut from, &mut to));
                }
            }
        });
        Self { port, ends }
    }

    pub fn url(&self) -> String {
        let dsn = cubrid_client::Dsn::parse(&url()).unwrap();
        assert!(dsn.password.is_empty(), "this test needs a user without a password");
        format!("cubrid://{}:@127.0.0.1:{}/{}", dsn.user, self.port, dsn.database)
    }

    pub fn cut(&self) {
        for end in self.ends.recv_timeout(Duration::from_secs(5)).unwrap() {
            end.shutdown(Shutdown::Both).unwrap();
        }
    }
}

fn is_closed<T: std::fmt::Debug>(result: QueryResult<T>) {
    assert!(
        matches!(result, Err(Error::DatabaseError(DatabaseErrorKind::ClosedConnection, _))),
        "{result:?}"
    );
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn a_commit_without_an_answer_breaks_the_connection() {
    items!("dc_tx_lost_commit");
    let (cable, observer) = (Cable::new(), &mut connect());
    let conn = &mut CubridConnection::establish(&cable.url()).unwrap();
    is_closed(conn.transaction(|conn| {
        add(conn, 1)?;
        cable.cut();
        QueryResult::Ok(())
    }));
    assert!(CubridTransactionManager::is_broken_transaction_manager(conn));
    assert!(matches!(add(conn, 2), Err(Error::BrokenTransactionManager)));
    assert!(matches!(conn.batch_execute("SELECT 1"), Err(Error::BrokenTransactionManager)));
    assert!(matches!(conn.transaction(|c| add(c, 3)), Err(Error::BrokenTransactionManager)));
    assert_eq!(ids(observer), []);
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn a_rollback_without_an_answer_breaks_the_connection() {
    items!("dc_tx_lost_rollback");
    let (cable, observer) = (Cable::new(), &mut connect());
    let conn = &mut CubridConnection::establish(&cable.url()).unwrap();
    CubridTransactionManager::begin_transaction(conn).unwrap();
    add(conn, 1).unwrap();
    cable.cut();
    is_closed(CubridTransactionManager::rollback_transaction(conn));
    assert!(CubridTransactionManager::is_broken_transaction_manager(conn));
    assert!(matches!(add(conn, 2), Err(Error::BrokenTransactionManager)));
    assert_eq!(ids(observer), []);
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn a_statement_without_an_answer_breaks_the_connection() {
    items!("dc_tx_lost_statement");
    let cable = Cable::new();
    let conn = &mut CubridConnection::establish(&cable.url()).unwrap();
    add(conn, 1).unwrap();
    cable.cut();
    is_closed(add(conn, 2));
    assert!(matches!(add(conn, 3), Err(Error::BrokenTransactionManager)));
    assert_eq!(ids(&mut connect()), [1]);
}
