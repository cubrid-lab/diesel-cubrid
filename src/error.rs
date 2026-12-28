//! Driver errors as Diesel errors.

use cubrid_client::Error as DriverError;
use cubrid_protocol::ProtocolError;
use diesel::result::{ConnectionError, DatabaseErrorInformation, DatabaseErrorKind, Error};

/// A server error. The CUBRID number stays visible at the end of the message.
#[derive(Debug, Default)]
struct ServerError {
    message: String,
    table: Option<String>,
    column: Option<String>,
    constraint: Option<String>,
}

impl DatabaseErrorInformation for ServerError {
    fn message(&self) -> &str {
        &self.message
    }
    fn details(&self) -> Option<&str> {
        None
    }
    fn hint(&self) -> Option<&str> {
        None
    }
    fn table_name(&self) -> Option<&str> {
        self.table.as_deref()
    }
    fn column_name(&self) -> Option<&str> {
        self.column.as_deref()
    }
    fn constraint_name(&self) -> Option<&str> {
        self.constraint.as_deref()
    }
    fn statement_position(&self) -> Option<i32> {
        None
    }
}

/// The text between two markers. The server sends names only inside its message, so a
/// message in another form simply yields no name.
fn between(text: &str, start: &str, end: &str) -> Option<String> {
    let (_, rest) = text.split_once(start)?;
    let (name, _) = rest.split_once(end)?;
    Some(name.to_owned())
}

// `docs/ERROR_CODES.md` lists the statement that produced each number.
const UNIQUE_VIOLATION: i32 = -670;
const FOREIGN_KEY_MISSING_PARENT: i32 = -922;
const FOREIGN_KEY_RESTRICTED: i32 = -924;
const NOT_NULL_VIOLATION: i32 = -631;
const NOT_NULL_MISSING_VALUE: i32 = -225;
/// The server rolled the whole transaction back to resolve a deadlock.
const UNILATERALLY_ABORTED: i32 = -72;

/// The number and text of an error that the server reported.
pub(crate) fn server_error(error: &DriverError) -> Option<(i32, &str)> {
    match error {
        DriverError::ServerError { code, message }
        | DriverError::Protocol(ProtocolError::ServerError { code, message }) => {
            Some((*code, message))
        }
        _ => None,
    }
}

/// Whether the error means that no part of the open transaction exists any more.
pub(crate) fn ended_transaction(error: &DriverError) -> bool {
    server_error(error).is_some_and(|(code, _)| code == UNILATERALLY_ABORTED)
}

fn kind_of(code: i32) -> DatabaseErrorKind {
    match code {
        UNIQUE_VIOLATION => DatabaseErrorKind::UniqueViolation,
        FOREIGN_KEY_MISSING_PARENT | FOREIGN_KEY_RESTRICTED => {
            DatabaseErrorKind::ForeignKeyViolation
        }
        NOT_NULL_VIOLATION | NOT_NULL_MISSING_VALUE => DatabaseErrorKind::NotNullViolation,
        UNILATERALLY_ABORTED => DatabaseErrorKind::SerializationFailure,
        _ => DatabaseErrorKind::Unknown,
    }
}

fn describe(code: i32, message: &str) -> ServerError {
    let message = message.trim();
    let mut error =
        ServerError { message: format!("{message} (CUBRID error {code})"), ..Default::default() };
    match code {
        UNIQUE_VIOLATION => {
            error.constraint = between(message, "INDEX ", "(");
            error.table = between(message, "ON CLASS ", "(");
        }
        FOREIGN_KEY_MISSING_PARENT | FOREIGN_KEY_RESTRICTED => {
            error.constraint = between(message, "foreign key '", "'");
        }
        NOT_NULL_MISSING_VALUE => error.column = between(message, "attribute \"", "\""),
        _ => {}
    }
    error
}

/// `connection_lost` separates a broken session from an error that left it usable.
pub(crate) fn to_diesel(error: DriverError, connection_lost: bool) -> Error {
    let (mut kind, info) = match server_error(&error) {
        Some((code, message)) => (kind_of(code), describe(code, message)),
        None => {
            let message = error.to_string();
            (DatabaseErrorKind::Unknown, ServerError { message, ..Default::default() })
        }
    };
    if connection_lost {
        kind = DatabaseErrorKind::ClosedConnection;
    }
    Error::DatabaseError(kind, Box::new(info))
}

pub(crate) fn to_connection_error(error: DriverError) -> ConnectionError {
    match error {
        DriverError::InvalidDsn(message) => ConnectionError::InvalidConnectionUrl(message),
        other => ConnectionError::BadConnection(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(code: i32, message: &str) -> (DatabaseErrorKind, ServerError) {
        (kind_of(code), describe(code, message))
    }

    // The messages are copied from CUBRID 11.4.7.
    #[test]
    fn unique_violation_names_the_index_and_table() {
        let (kind, info) = info(
            -670,
            "Operation would have caused one or more unique constraint violations. INDEX \
             u_e_t_u(B+tree: 0|4352|4353) ON CLASS dba.e_t(CLASS_OID: 0|208|291). key: 1(OID: \
             0|4417|2).",
        );
        assert_eq!(kind, DatabaseErrorKind::UniqueViolation);
        assert_eq!(info.constraint_name(), Some("u_e_t_u"));
        assert_eq!(info.table_name(), Some("dba.e_t"));
        assert!(info.message().ends_with("(CUBRID error -670)"));
    }

    #[test]
    fn foreign_key_violation_names_the_constraint() {
        let (kind, info) =
            info(-924, "Update/Delete operations are restricted by the foreign key 'fk_p'.");
        assert_eq!(kind, DatabaseErrorKind::ForeignKeyViolation);
        assert_eq!(info.constraint_name(), Some("fk_p"));
    }

    #[test]
    fn unknown_code_keeps_its_message_and_invents_no_name() {
        let (kind, info) = info(-493, "Syntax: Unknown class \"dba.nope_t\". ");
        assert_eq!(kind, DatabaseErrorKind::Unknown);
        assert_eq!(info.message(), "Syntax: Unknown class \"dba.nope_t\". (CUBRID error -493)");
        assert_eq!(info.table_name(), None);
    }

    #[test]
    fn a_lost_connection_is_never_reported_as_a_constraint_error() {
        let io = DriverError::Io(std::io::Error::from(std::io::ErrorKind::TimedOut));
        let Error::DatabaseError(kind, _) = to_diesel(io, true) else { panic!("wrong variant") };
        assert_eq!(kind, DatabaseErrorKind::ClosedConnection);
    }
}
