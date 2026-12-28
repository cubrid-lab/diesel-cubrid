# Error codes

How server errors become Diesel errors. The numbers were observed through `cubrid-client` on 11.4.7.1995 and 11.2.9.0866 (2026-12-28) and are the same on both. `tests/live/errors.rs` repeats the constraint, syntax and lock timeout rows, and `tests/live/transactions.rs` the deadlock.

| Statement | Number | `DatabaseErrorKind` |
|---|---:|---|
| Insert or update that repeats a unique or primary key | -670 | `UniqueViolation` |
| Insert or update without a matching parent row | -922 | `ForeignKeyViolation` |
| Delete or update of a parent row that has children | -924 | `ForeignKeyViolation` |
| `NULL` for a `NOT NULL` column | -631 | `NotNullViolation` |
| Insert that leaves out a `NOT NULL` column without a default | -225 | `NotNullViolation` |
| Statement of the transaction that lost a deadlock | -72 | `SerializationFailure` |
| Lock timeout | -75 | `Unknown` |
| Syntax error, unknown table | -493 | `Unknown` |
| Value too long, number out of range, division by zero | -494 | `Unknown` |
| Empty statement | -424 | `Unknown` |

- **Message:** it keeps the server's text and ends with `(CUBRID error N)`, so a number that has no kind of its own can still be recognized.
- **Names:** the server sends names only inside its text. `constraint_name()` is set for -670, -922 and -924, `table_name()` for -670 and `column_name()` for -225.
- **`CHECK`:** CUBRID accepts `CHECK` constraints in a table definition and does not enforce them, so `CheckViolation` never occurs.
- **Deadlock:** -72 means that the server already rolled the whole transaction back. Later statements of that transaction fail with `TransactionRolledBackByDatabase`, because the server would run them in a new transaction. Start the transaction again from the beginning.
- **Lock timeout:** -75 undoes one statement. The transaction and its other work continue, so this is not reported as a serialization failure.
- **Lost connection:** a request without an answer gives `ClosedConnection`, never a constraint kind. The connection then refuses every call. When the request was a write or a `COMMIT`, the server may or may not have applied it. This crate never repeats it.
