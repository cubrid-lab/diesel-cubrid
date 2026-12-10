# Product requirements

A Rust developer who uses Diesel can build, run and migrate an application against CUBRID with Diesel's documented API. Behavior that CUBRID cannot provide is rejected explicitly. Scope is the synchronous path first; async support is evaluated only after the synchronous contract is verified.

## Planned capabilities and acceptance

### prove the Diesel backend contract (DIESEL-01)
Build a compile-only skeleton of `Backend`, `SqlDialect`, `TypeMetadata`, `Connection` and supporting types on the pinned Diesel minor. Accept when the skeleton compiles with the declared Rust version, the opt-in feature is documented, and an upgrade checklist for the next Diesel minor exists.

### establish the CUBRID SQL dialect evidence (DIESEL-02)
Run an evidence matrix on a live CUBRID 11.4 server for returning, upsert, limit/offset, quoting, concatenation, boolean, savepoints and default-value syntax. Accept when each row records the statement, server build and result, and the dialect choices in the architecture trace to a row.

### decide the bind-parameter strategy (DIESEL-03)
Determine whether the driver binds parameters server-side or interpolates them. Accept when each supported type is exercised with quotes, backslashes, NUL, multi-byte text and binary values and no value changes the statement structure; or when write support is blocked until the driver provides verified binding.

### generate CUBRID SQL (DIESEL-04)
Implement the query builder and dialect selections. Accept when representative Diesel queries render SQL that a live server accepts and unsupported constructs fail to compile or return a typed error.

### map data types (DIESEL-05, DIESEL-18)
Map the base Diesel SQL types and the supported date/time types to CUBRID types and the driver's value type. Accept when each mapped type round-trips including NULL and boundary values, and types represented only as raw bytes or strings in the driver are not advertised as supported.

### provide a synchronous connection (DIESEL-06)
Implement `establish`, batch execution, query loading and affected-row counts. Accept when `Connection` operations run against a live server and a failed or interrupted request never leaves a connection that can serve a later request with misaligned data.

### support transactions and savepoints (DIESEL-07)
Provide transaction, nested transaction and rollback semantics. Accept when a second session proves isolation before and after commit and rollback, nested rollback restores the outer state, and the manager never emits an unsupported statement.

### map errors (DIESEL-08)
Map driver errors to Diesel's error kinds. Accept when unique, foreign-key, not-null and serialization failures map to the matching kind from observed server codes and everything else is reported as unknown without losing the message.

### return generated identifiers (DIESEL-09)
Offer a documented way to obtain generated keys without `RETURNING`. Accept when single-row, multi-row and failed inserts return correct or explicitly absent keys on the same session, and the API cannot return another session's key.

### verify CRUD on a live server (DIESEL-10)
Accept when insert, select, update, delete, filtering, ordering, limit/offset, joins and aggregates pass against CUBRID 11.4 using uniquely named tables, and skipped live tests are never reported as passes.

### integrate connection pooling (DIESEL-11)
Provide `R2D2Connection` support. Accept when a pooled connection that is closed, interrupted or mid-transaction is discarded rather than reused.

### describe schema metadata (DIESEL-12)
Document and, if justified, provide a library helper for producing `table!` declarations from the catalog. Accept when owner-qualified and quoted names, column order and nullability are preserved and unsupported types are reported, not guessed.

### support migrations (DIESEL-13)
Support Diesel's migration harness for CUBRID. Accept when pending migrations apply and revert on a live server, the version table is created idempotently, and the documented behavior of a failing migration matches observation.

### evaluate asynchronous support (DIESEL-14)
Accept when a written assessment states whether an async connection is feasible on the async driver, which driver defects block it, and a decision to proceed or defer.

### qualify packaging and compatibility (DIESEL-15, DIESEL-16)
Accept when a clean external consumer builds with the declared Rust version, the support matrix lists only executed combinations, release is blocked until dependencies are published, and a getting-started guide runs as written.

### evaluate upsert (DIESEL-17)
Decide between a CUBRID-specific rendering and rejecting Diesel's upsert DSL. Accept when behavior is verified live and documented either way.

## Boundaries

No separate ORM framework, query DSL or derive macros beyond what Diesel provides. No code generation tooling that duplicates Diesel's command-line tool in the first releases. No automatic schema diffing. No claim of support for a Diesel minor, CUBRID version or Rust version that has not been built and run. Incremental 0.x releases only; no API freeze commitment.

## Official references

- [Diesel guide and documentation](https://diesel.rs/guides/) and the [`Backend` trait](https://docs.rs/diesel/2.4.1/diesel/backend/trait.Backend.html)
- [CUBRID data types](https://github.com/CUBRID/cubrid-manual/blob/fe09d0426be26ab70bef8bc8bbeab4a6f9cb07ba/en/sql/datatype.rst)
- [CUBRID INSERT](https://github.com/CUBRID/cubrid-manual/blob/fe09d0426be26ab70bef8bc8bbeab4a6f9cb07ba/en/sql/query/insert.rst)
- [CUBRID transactions](https://github.com/CUBRID/cubrid-manual/blob/fe09d0426be26ab70bef8bc8bbeab4a6f9cb07ba/en/sql/transaction.rst)
- [CUBRID catalog](https://github.com/CUBRID/cubrid-manual/blob/fe09d0426be26ab70bef8bc8bbeab4a6f9cb07ba/en/sql/catalog.rst)
