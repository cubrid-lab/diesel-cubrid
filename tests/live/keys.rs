//! What `last_insert_id` returns. `docs/GENERATED_KEYS.md` states the same rules.

use diesel::prelude::*;
use diesel::result::Error;
use diesel_cubrid::CubridConnection;

use crate::{Tables, connect};

diesel::table! {
    #[sql_name = "dc_keys"]
    keyed (id) {
        id -> Integer,
        u -> Integer,
    }
}

type Keys = QueryResult<Option<i64>>;

fn insert(conn: &mut CubridConnection, u: i32) -> QueryResult<usize> {
    diesel::insert_into(keyed::table).values(keyed::u.eq(u)).execute(conn)
}

fn stored(conn: &mut CubridConnection) -> Vec<(i32, i32)> {
    keyed::table.order(keyed::u).load(conn).unwrap()
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn last_insert_id() {
    let columns = "id INT AUTO_INCREMENT PRIMARY KEY, u INT UNIQUE";
    let _tables = Tables::create(&[("dc_keys", columns)]);
    let conn = &mut connect();
    let key = |id: i64| -> Keys { Ok(Some(id)) };

    // A session that has generated nothing has no key, whatever other sessions did.
    assert_eq!(conn.last_insert_id(), Ok(None));
    insert(conn, 10).unwrap();
    assert_eq!(conn.last_insert_id(), key(1));
    assert_eq!(connect().last_insert_id(), Ok(None));

    // Several rows: the key of the first one.
    let rows = vec![keyed::u.eq(20), keyed::u.eq(21), keyed::u.eq(22)];
    diesel::insert_into(keyed::table).values(rows).execute(conn).unwrap();
    assert_eq!(stored(conn), [(1, 10), (2, 20), (3, 21), (4, 22)]);
    assert_eq!(conn.last_insert_id(), key(2));

    // A failed insert uses up key 5 and leaves the previous answer in place.
    insert(conn, 10).unwrap_err();
    assert_eq!(conn.last_insert_id(), key(2));

    // So does an insert that brings its own key.
    let own = (keyed::id.eq(100), keyed::u.eq(30));
    diesel::insert_into(keyed::table).values(own).execute(conn).unwrap();
    assert_eq!(conn.last_insert_id(), key(2));

    // A rollback removes the row, but neither the answer nor the used key comes back.
    let undone = conn.transaction(|conn| {
        insert(conn, 40)?;
        assert_eq!(conn.last_insert_id(), key(6));
        Err::<(), _>(Error::RollbackTransaction)
    });
    assert_eq!(undone, Err(Error::RollbackTransaction));
    assert_eq!(conn.last_insert_id(), key(6));

    // Another session's insert does not change this session's answer.
    let other = &mut connect();
    insert(other, 50).unwrap();
    assert_eq!(other.last_insert_id(), key(7));
    assert_eq!(conn.last_insert_id(), key(6));
    assert_eq!(stored(conn), [(1, 10), (2, 20), (3, 21), (4, 22), (100, 30), (7, 50)]);
}

/// Two sessions insert at the same time, and each always reads its own key back.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn concurrent_sessions_read_their_own_keys() {
    diesel::table! {
        #[sql_name = "dc_keys_concurrent"]
        concurrent (id) {
            id -> Integer,
            owner -> Integer,
        }
    }
    let columns = "id INT AUTO_INCREMENT PRIMARY KEY, owner INT";
    let _tables = Tables::create(&[("dc_keys_concurrent", columns)]);
    let workers: Vec<_> = (0..4)
        .map(|owner| {
            std::thread::spawn(move || {
                let conn = &mut connect();
                for _ in 0..50 {
                    let row = concurrent::owner.eq(owner);
                    diesel::insert_into(concurrent::table).values(row).execute(conn).unwrap();
                    let id = conn.last_insert_id().unwrap().unwrap() as i32;
                    let stored = concurrent::table.find(id).select(concurrent::owner).first(conn);
                    assert_eq!(stored, Ok(owner));
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().unwrap();
    }
    assert_eq!(concurrent::table.count().get_result(&mut connect()), Ok(200));
}
