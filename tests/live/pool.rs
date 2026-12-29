use diesel::connection::TransactionManager;
use diesel::prelude::*;
use diesel::r2d2::{ConnectionManager, Pool};
use diesel_cubrid::{CubridConnection, CubridTransactionManager};

use crate::transactions::Cable;
use crate::{Tables, connect, url};

type CubridPool = Pool<ConnectionManager<CubridConnection>>;

/// One connection at most, so every checkout would get the same session back.
fn pool(url: String) -> CubridPool {
    Pool::builder()
        .max_size(1)
        .test_on_check_out(true)
        .build(ConnectionManager::new(url))
        .expect("pool")
}

macro_rules! items {
    ($name:literal) => {
        diesel::table! {
            #[sql_name = $name]
            items (id) {
                id -> Integer,
            }
        }
        let _tables = Tables::create(&[($name, "id INT PRIMARY KEY")]);
    };
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn an_open_transaction_is_not_handed_to_the_next_borrower() {
    items!("dc_pool_tx");
    let pool = pool(url());
    {
        let conn = &mut pool.get().unwrap();
        CubridTransactionManager::begin_transaction(&mut **conn).unwrap();
        diesel::insert_into(items::table).values(items::id.eq(1)).execute(conn).unwrap();
        // Returned to the pool without COMMIT or ROLLBACK.
    }
    let conn = &mut pool.get().unwrap();
    assert_eq!(items::table.select(items::id).load::<i32>(conn), Ok(vec![]));
    // The next borrower works in autocommit mode, on a session without leftovers.
    diesel::insert_into(items::table).values(items::id.eq(1)).execute(conn).unwrap();
    assert_eq!(items::table.select(items::id).load::<i32>(&mut connect()), Ok(vec![1]));
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn a_pooled_connection_runs_transactions() {
    items!("dc_pool_ok");
    let pool = pool(url());
    for id in 1..=2 {
        let conn = &mut pool.get().unwrap();
        conn.transaction(|conn| {
            diesel::insert_into(items::table).values(items::id.eq(id)).execute(conn)
        })
        .unwrap();
    }
    assert_eq!(
        items::table.select(items::id).order(items::id).load(&mut connect()),
        Ok(vec![1, 2])
    );
}

/// A borrower never gets a connection that was cut while it waited in the pool, nor one that
/// was cut while somebody used it.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn a_lost_connection_is_replaced() {
    items!("dc_pool_lost");
    let cable = Cable::new();
    let pool = pool(cable.url());
    let add = |conn: &mut CubridConnection, id: i32| {
        diesel::insert_into(items::table).values(items::id.eq(id)).execute(conn)
    };
    add(&mut pool.get().unwrap(), 1).unwrap();
    cable.cut();
    {
        let conn = &mut pool.get().unwrap();
        add(conn, 2).unwrap();
        cable.cut();
        add(conn, 3).unwrap_err();
    }
    add(&mut pool.get().unwrap(), 4).unwrap();
    let ids = items::table.select(items::id).order(items::id).load(&mut connect());
    assert_eq!(ids, Ok(vec![1, 2, 4]));
}
