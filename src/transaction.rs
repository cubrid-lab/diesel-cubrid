//! Transactions on top of autocommit and savepoints.

use std::num::NonZeroU32;

use diesel::QueryResult;
use diesel::connection::{
    Connection, InstrumentationEvent, SimpleConnection, TransactionDepthChange, TransactionManager,
    TransactionManagerStatus,
};
use diesel::result::Error;

use crate::CubridConnection;

/// Manages transactions of a [`CubridConnection`].
///
/// CUBRID has no `BEGIN` and no `RELEASE SAVEPOINT`:
///
/// - The outermost transaction turns autocommit off, and `COMMIT` or `ROLLBACK` turns it on again.
/// - A nested transaction creates a savepoint. Rolling it back returns to that savepoint.
///   Committing it sends nothing; the work belongs to the outer transaction from then on.
#[derive(Debug, Default)]
pub struct CubridTransactionManager {
    pub(crate) status: TransactionManagerStatus,
}

fn savepoint(depth: NonZeroU32) -> String {
    format!("diesel_savepoint_{depth}")
}

fn depth(conn: &CubridConnection) -> QueryResult<NonZeroU32> {
    conn.transaction_state.status.transaction_depth()?.ok_or(Error::NotInTransaction)
}

fn change_depth(conn: &mut CubridConnection, change: TransactionDepthChange) -> QueryResult<()> {
    conn.transaction_state.status.transaction_state()?.change_transaction_depth(change)
}

impl TransactionManager<CubridConnection> for CubridTransactionManager {
    type TransactionStateData = Self;

    fn begin_transaction(conn: &mut CubridConnection) -> QueryResult<()> {
        let outer = conn.transaction_state.status.transaction_depth()?;
        let depth = outer.map_or(NonZeroU32::MIN, |depth| depth.saturating_add(1));
        conn.instrumentation().on_connection_event(InstrumentationEvent::begin_transaction(depth));
        match outer {
            None => conn.client.set_auto_commit(false),
            Some(outer) => conn.batch_execute(&format!("SAVEPOINT {}", savepoint(outer)))?,
        }
        change_depth(conn, TransactionDepthChange::IncreaseDepth)
    }

    fn rollback_transaction(conn: &mut CubridConnection) -> QueryResult<()> {
        let depth = depth(conn)?;
        conn.instrumentation()
            .on_connection_event(InstrumentationEvent::rollback_transaction(depth));
        match NonZeroU32::new(depth.get() - 1) {
            // After a deadlock the savepoints are gone together with the transaction, and the
            // outer levels learn about it when they try to continue.
            Some(_) if conn.transaction_state.status.is_rolled_back_by_database() => {}
            Some(outer) => {
                let sql = format!("ROLLBACK TO SAVEPOINT {}", savepoint(outer));
                if let Err(error) = conn.batch_execute(&sql) {
                    // The inner work may still be there, so nothing on this session is safe.
                    conn.transaction_state.status.set_in_error();
                    return Err(error);
                }
            }
            None => return conn.end_transaction(cubrid_client::Client::rollback),
        }
        change_depth(conn, TransactionDepthChange::DecreaseDepth)
    }

    fn commit_transaction(conn: &mut CubridConnection) -> QueryResult<()> {
        let depth = depth(conn)?;
        if conn.transaction_state.status.is_rolled_back_by_database() {
            Self::rollback_transaction(conn)?;
            return Err(Error::TransactionRolledBackByDatabase);
        }
        conn.instrumentation().on_connection_event(InstrumentationEvent::commit_transaction(depth));
        if depth.get() == 1 {
            return conn.end_transaction(cubrid_client::Client::commit);
        }
        change_depth(conn, TransactionDepthChange::DecreaseDepth)
    }

    fn transaction_manager_status_mut(
        conn: &mut CubridConnection,
    ) -> &mut TransactionManagerStatus {
        &mut conn.transaction_state.status
    }
}
