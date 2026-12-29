//! Tests against a real CUBRID server.
//!
//! They are ignored by default, so `cargo test` reports them as ignored, never as passed:
//!
//! ```text
//! CUBRID_TEST_URL=cubrid://dba:@127.0.0.1:33000/testdb \
//!     cargo test --all-features --test live -- --ignored
//! ```
//!
//! Each test creates tables whose names start with `dc_` and the name of the test, and
//! drops them again. A table of that name that already exists makes the test fail instead of
//! being replaced. The tests in `schema.rs` do the same with users.

mod crud;
mod errors;
mod keys;
mod migrations;
#[cfg(feature = "r2d2")]
mod pool;
#[cfg(feature = "chrono")]
mod schema;
mod transactions;
mod type_audit;
mod types;
mod upsert;

use diesel::connection::SimpleConnection;
use diesel::prelude::*;
use diesel_cubrid::CubridConnection;

pub fn url() -> String {
    std::env::var("CUBRID_TEST_URL").expect("set CUBRID_TEST_URL to a disposable database")
}

pub fn connect() -> CubridConnection {
    CubridConnection::establish(&url()).expect("connect")
}

/// Runs a statement that cleans up in a `Drop`. A failure is reported only when the test
/// is not failing already, because a second panic would end the whole run.
pub fn clean_up(statement: &str) {
    let done = CubridConnection::establish(&url())
        .map_err(|e| e.to_string())
        .and_then(|mut conn| conn.batch_execute(statement).map_err(|e| e.to_string()));
    if !std::thread::panicking() {
        done.expect(statement);
    }
}

/// Creates tables and drops them when the test ends, also after a panic.
pub struct Tables(Vec<String>);

impl Tables {
    /// `definitions` are pairs of a table name and its column list.
    pub fn create(definitions: &[(&str, &str)]) -> Self {
        let mut conn = connect();
        let mut tables = Self(Vec::new());
        for (name, columns) in definitions {
            conn.batch_execute(&format!("CREATE TABLE {name} ({columns})")).expect("create table");
            tables.0.push((*name).to_owned());
        }
        tables
    }
}

impl Drop for Tables {
    fn drop(&mut self) {
        for name in self.0.iter().rev() {
            clean_up(&format!("DROP TABLE {name}"));
        }
    }
}

#[derive(QueryableByName)]
struct Version {
    #[diesel(sql_type = diesel::sql_types::Text)]
    version: String,
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn server_build() {
    let version: Version =
        diesel::sql_query("SELECT VERSION() AS version").get_result(&mut connect()).unwrap();
    println!("CUBRID {}", version.version);
}
