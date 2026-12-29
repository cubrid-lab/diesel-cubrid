//! The synchronous connection.

use cubrid_client::{Client, Dsn, Error as DriverError};
use cubrid_protocol::value::Value;
use diesel::connection::{
    CacheSize, Connection, ConnectionSealed, DebugQuery, DefaultLoadingMode, DynInstrumentation,
    Instrumentation, InstrumentationEvent, LoadConnection, SimpleConnection, StrQueryHelper,
    TransactionDepthChange,
};
use diesel::expression::QueryMetadata;
use diesel::query_builder::{Query, QueryBuilder, QueryFragment, QueryId};
use diesel::result::{ConnectionResult, Error, QueryResult};

use crate::error::{ended_transaction, to_connection_error, to_diesel};
use crate::{
    Cubrid, CubridBindCollector, CubridCursor, CubridQueryBuilder, CubridRow,
    CubridTransactionManager,
};

/// A synchronous connection to a CUBRID broker.
///
/// # URL
///
/// ```text
/// cubrid://user:password@host:port/database[?timeout=30]
/// ```
///
/// Percent-encode reserved characters in the user name and the password. `timeout` is the
/// limit in seconds for each request; the driver documents the other options. Autocommit
/// always starts switched on, whatever the URL says, because Diesel's transaction functions
/// control it.
///
/// The password never appears in an error or in an instrumentation event.
pub struct CubridConnection {
    pub(crate) client: Client,
    pub(crate) transaction_state: CubridTransactionManager,
    instrumentation: DynInstrumentation,
}

impl CubridConnection {
    /// The key that `AUTO_INCREMENT` generated for the last insert on this connection.
    ///
    /// `None` means that this session has not generated a key yet. See
    /// `docs/GENERATED_KEYS.md` for inserts of several rows, failed inserts and rollbacks.
    ///
    /// After an `ON DUPLICATE KEY UPDATE` without a key value that updated a stored row, no
    /// row has the returned key.
    pub fn last_insert_id(&mut self) -> QueryResult<Option<i64>> {
        let text = self.run("SELECT LAST_INSERT_ID()", Client::last_insert_id)?;
        if text.is_empty() {
            return Ok(None);
        }
        text.parse().map(Some).map_err(|_| {
            Error::DeserializationError("LAST_INSERT_ID() is not a 64-bit integer".into())
        })
    }

    /// Whether the session can no longer be used.
    fn is_lost(&self) -> bool {
        self.client.is_closed()
    }

    /// Send something to the server and translate a failure.
    fn call<T>(
        &mut self,
        request: impl FnOnce(&mut Client) -> Result<T, DriverError>,
    ) -> QueryResult<T> {
        request(&mut self.client).map_err(|error| {
            let lost = self.is_lost();
            if lost {
                self.transaction_state.status.set_in_error();
            } else if ended_transaction(&error) {
                self.transaction_state.status.set_rolled_back_by_database();
            }
            to_diesel(error, lost)
        })
    }

    /// Refuse to run a statement where it would not belong to the caller's transaction.
    fn check_state(&self) -> QueryResult<()> {
        self.transaction_state.status.transaction_depth()?;
        if self.transaction_state.status.is_rolled_back_by_database() {
            return Err(Error::TransactionRolledBackByDatabase);
        }
        Ok(())
    }

    fn run<T>(
        &mut self,
        sql: &str,
        request: impl FnOnce(&mut Client) -> Result<T, DriverError>,
    ) -> QueryResult<T> {
        self.run_instrumented(&StrQueryHelper::new(sql), request)
    }

    fn run_instrumented<T>(
        &mut self,
        query: &dyn DebugQuery,
        request: impl FnOnce(&mut Client) -> Result<T, DriverError>,
    ) -> QueryResult<T> {
        self.check_state()?;
        self.instrumentation.on_connection_event(InstrumentationEvent::start_query(query));
        let result = self.call(request);
        self.instrumentation
            .on_connection_event(InstrumentationEvent::finish_query(query, result.as_ref().err()));
        result
    }

    fn run_query<T, R>(
        &mut self,
        source: &T,
        request: impl FnOnce(&mut Client, &str, &[Value]) -> Result<R, DriverError>,
    ) -> QueryResult<R>
    where
        T: QueryFragment<Cubrid>,
    {
        let mut builder = CubridQueryBuilder::default();
        source.to_sql(&mut builder, &Cubrid)?;
        let sql = builder.finish();
        let mut binds = CubridBindCollector::default();
        source.collect_binds(&mut binds, &mut (), &Cubrid)?;
        let binds = binds.into_values();
        self.run_instrumented(&diesel::debug_query::<Cubrid, _>(source), |client| {
            request(client, &sql, &binds)
        })
    }

    /// Commit or roll back the outermost transaction and return to autocommit.
    pub(crate) fn end_transaction(
        &mut self,
        request: impl FnOnce(&mut Client) -> Result<(), DriverError>,
    ) -> QueryResult<()> {
        let result = self.call(request);
        self.client.set_auto_commit(true);
        match result {
            Ok(()) => self
                .transaction_state
                .status
                .transaction_state()?
                .change_transaction_depth(TransactionDepthChange::DecreaseDepth),
            Err(error) => {
                // Whether the server applied the request is unknown.
                self.transaction_state.status.set_in_error();
                Err(error)
            }
        }
    }
}

impl SimpleConnection for CubridConnection {
    fn batch_execute(&mut self, query: &str) -> QueryResult<()> {
        self.run(query, |client| client.execute(query, &[]).map(drop))
    }
}

impl ConnectionSealed for CubridConnection {}

/// The URL without its password, for instrumentation.
fn redacted(url: &str) -> String {
    match Dsn::parse(url) {
        Ok(dsn) => format!("cubrid://{}:***@{}:{}/{}", dsn.user, dsn.host, dsn.port, dsn.database),
        Err(_) => "cubrid://***".to_owned(),
    }
}

impl Connection for CubridConnection {
    type Backend = Cubrid;
    type TransactionManager = CubridTransactionManager;

    fn establish(database_url: &str) -> ConnectionResult<Self> {
        let mut instrumentation = DynInstrumentation::default_instrumentation();
        let shown = redacted(database_url);
        instrumentation
            .on_connection_event(InstrumentationEvent::start_establish_connection(&shown));
        let result = Client::connect(database_url).map_err(to_connection_error);
        instrumentation.on_connection_event(InstrumentationEvent::finish_establish_connection(
            &shown,
            result.as_ref().err(),
        ));
        let mut client = result?;
        client.set_auto_commit(true);
        Ok(Self { client, transaction_state: CubridTransactionManager::default(), instrumentation })
    }

    fn execute_returning_count<T>(&mut self, source: &T) -> QueryResult<usize>
    where
        T: QueryFragment<Cubrid> + QueryId,
    {
        let count = self.run_query(source, |client, sql, binds| client.execute(sql, binds))?;
        usize::try_from(count).map_err(Error::IntegerConversion)
    }

    fn transaction_state(&mut self) -> &mut CubridTransactionManager {
        &mut self.transaction_state
    }

    fn instrumentation(&mut self) -> &mut dyn Instrumentation {
        &mut *self.instrumentation
    }

    fn set_instrumentation(&mut self, instrumentation: impl Instrumentation) {
        self.instrumentation = instrumentation.into();
    }

    /// Has no effect: every statement is prepared, executed and closed.
    fn set_prepared_statement_cache_size(&mut self, _: CacheSize) {}
}

impl LoadConnection<DefaultLoadingMode> for CubridConnection {
    type Cursor<'conn, 'query> = CubridCursor;
    type Row<'conn, 'query> = CubridRow;

    fn load<'conn, 'query, T>(&'conn mut self, source: T) -> QueryResult<CubridCursor>
    where
        T: Query + QueryFragment<Cubrid> + QueryId + 'query,
        Cubrid: QueryMetadata<T::SqlType>,
    {
        self.run_query(&source, |client, sql, binds| client.query(sql, binds))
            .map(CubridCursor::new)
    }
}

impl diesel::migration::MigrationConnection for CubridConnection {
    fn setup(&mut self) -> QueryResult<usize> {
        use diesel::RunQueryDsl;
        diesel::sql_query(diesel::migration::CREATE_MIGRATIONS_TABLE).execute(self)
    }
}

#[cfg(feature = "r2d2")]
impl diesel::r2d2::R2D2Connection for CubridConnection {
    fn ping(&mut self) -> QueryResult<()> {
        self.check_state()?;
        self.call(Client::ping).map(drop)
    }

    /// A connection that comes back with an open transaction is broken too. The pool drops
    /// it, and closing the session makes the server roll the transaction back.
    fn is_broken(&mut self) -> bool {
        use diesel::connection::TransactionManager;
        self.is_lost() || CubridTransactionManager::is_broken_transaction_manager(self)
    }
}
