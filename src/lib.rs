//! CUBRID backend for [Diesel](https://diesel.rs).
//!
//! ```no_run
//! use diesel::prelude::*;
//! use diesel_cubrid::CubridConnection;
//!
//! diesel::table! {
//!     users (id) {
//!         id -> Integer,
//!         name -> Text,
//!     }
//! }
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let mut conn = CubridConnection::establish("cubrid://dba:@127.0.0.1:33000/testdb")?;
//! diesel::insert_into(users::table)
//!     .values(users::name.eq("Ada"))
//!     .execute(&mut conn)?;
//! let id = conn.last_insert_id()?;
//! let name: String = users::table.find(id.unwrap() as i32).select(users::name).first(&mut conn)?;
//! # Ok(())
//! # }
//! ```
//!
//! `docs/SUPPORT_MATRIX.md` in the repository lists what was verified and what is not
//! supported.
//!
//! # What does not compile
//!
//! CUBRID has no `RETURNING` clause, so `get_result` on an insert, update or delete is a
//! compile error. Read a generated key with [`CubridConnection::last_insert_id`].
//!
//! ```compile_fail,E0277
//! # use diesel::prelude::*;
//! # diesel::table! { users (id) { id -> Integer, name -> Text, } }
//! # let conn: &mut diesel_cubrid::CubridConnection = todo!();
//! let id: i32 = diesel::insert_into(users::table)
//!     .values(users::name.eq("Ada"))
//!     .returning(users::id)
//!     .get_result(conn)
//!     .unwrap();
//! ```
//!
//! It has no `ON CONFLICT` clause either. Its `ON DUPLICATE KEY UPDATE` reacts to every unique
//! key of the table, not to the one that `on_conflict` names, so it is not used in its place.
//! `docs/UPSERT.md` shows what to write instead.
//!
//! ```compile_fail,E0277
//! # use diesel::prelude::*;
//! # diesel::table! { users (id) { id -> Integer, name -> Text, } }
//! # let conn: &mut diesel_cubrid::CubridConnection = todo!();
//! diesel::insert_into(users::table)
//!     .values(users::name.eq("Ada"))
//!     .on_conflict(users::id)
//!     .do_nothing()
//!     .execute(conn)
//!     .unwrap();
//! ```
//!
//! # Pool
//!
//! With the `r2d2` feature, `diesel::r2d2` works as usual:
//!
//! ```no_run
//! # #[cfg(feature = "r2d2")]
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use diesel::r2d2::{ConnectionManager, Pool};
//! use diesel_cubrid::CubridConnection;
//!
//! let manager = ConnectionManager::<CubridConnection>::new("cubrid://dba:@127.0.0.1:33000/testdb");
//! let pool = Pool::builder().max_size(8).test_on_check_out(true).build(manager)?;
//! let mut conn = pool.get()?;
//! # Ok(())
//! # }
//! # #[cfg(not(feature = "r2d2"))]
//! # fn main() {}
//! ```
//!
//! A connection that was lost, or that comes back with an open transaction, is closed instead
//! of being handed out again. The server then rolls the transaction back.

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod backend;
mod connection;
mod error;
mod query_builder;
mod row;
mod transaction;
mod types;
mod value;

/// Compiles the program of the guide with the doc tests. CI also runs it against a server.
#[cfg(doctest)]
#[doc = include_str!("../docs/GETTING_STARTED.md")]
mod getting_started {}

/// Compiles the declarations of the page with the doc tests.
#[cfg(doctest)]
#[doc = include_str!("../docs/SCHEMA.md")]
mod schema {}

pub use backend::Cubrid;
pub use connection::CubridConnection;
pub use query_builder::CubridQueryBuilder;
pub use row::{CubridCursor, CubridField, CubridRow};
pub use transaction::CubridTransactionManager;
pub use value::{CubridBind, CubridBindCollector, CubridType, CubridValue};

/// Compiles the example of the page with the doc tests.
#[cfg(doctest)]
#[doc = include_str!("../docs/UPSERT.md")]
mod upsert {}

/// Diesel's other upsert functions do not compile either.
///
/// The same insert without them does, so the errors below come from them:
///
/// ```no_run
/// # use diesel::prelude::*;
/// # diesel::table! { users (id) { id -> Integer, name -> Text, } }
/// # let conn: &mut diesel_cubrid::CubridConnection = todo!();
/// diesel::insert_into(users::table).values(users::name.eq("Ada")).execute(conn).unwrap();
/// ```
///
/// ```compile_fail,E0277
/// # use diesel::prelude::*;
/// # diesel::table! { users (id) { id -> Integer, name -> Text, } }
/// # let conn: &mut diesel_cubrid::CubridConnection = todo!();
/// diesel::insert_into(users::table)
///     .values(users::name.eq("Ada"))
///     .on_conflict_do_nothing()
///     .execute(conn)
///     .unwrap();
/// ```
///
/// ```compile_fail,E0277
/// # use diesel::prelude::*;
/// # diesel::table! { users (id) { id -> Integer, name -> Text, } }
/// # let conn: &mut diesel_cubrid::CubridConnection = todo!();
/// diesel::insert_into(users::table)
///     .values(users::name.eq("Ada"))
///     .on_conflict(users::id)
///     .do_update()
///     .set(users::name.eq(diesel::upsert::excluded(users::name)))
///     .execute(conn)
///     .unwrap();
/// ```
///
/// ```compile_fail,E0277
/// # use diesel::prelude::*;
/// # diesel::table! { users (id) { id -> Integer, name -> Text, } }
/// # let conn: &mut diesel_cubrid::CubridConnection = todo!();
/// diesel::replace_into(users::table).values(users::name.eq("Ada")).execute(conn).unwrap();
/// ```
///
/// ```compile_fail,E0277
/// # use diesel::prelude::*;
/// # diesel::table! { users (id) { id -> Integer, name -> Text, } }
/// # let conn: &mut diesel_cubrid::CubridConnection = todo!();
/// diesel::insert_or_ignore_into(users::table)
///     .values(users::name.eq("Ada"))
///     .execute(conn)
///     .unwrap();
/// ```
#[cfg(doctest)]
mod no_upsert {}
