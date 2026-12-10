# Decision record index

A maintainer records the decision date, context, options, tradeoffs and evidence before marking an entry accepted. Replaced decisions remain discoverable. Nothing below is accepted.

| Decision awaiting evidence | State | Required evidence | Work item |
|---|---|---|---|
| Opt into Diesel's unstable third-party backend API and pin one Diesel minor | Proposed | A compile-only backend skeleton on the pinned Diesel version; a written upgrade procedure for each Diesel minor | DIESEL-01 |
| Bind parameters: typed driver binding or escaped interpolation | Proposed | Live proof of the driver's binding path, or an adversarial escaping test set, for every supported type | DIESEL-03 |
| Dedicated CUBRID SQL dialect instead of reusing another backend's SQL generation | Proposed | Evidence matrix of accepted and rejected statements on a live server | DIESEL-02 |
| Transaction manager with savepoint rollback but no savepoint release | Proposed | Live savepoint behavior including nesting, failure and reuse after rollback | DIESEL-07 |
| Generated key retrieval without `RETURNING` | Proposed | Live behavior of `LAST_INSERT_ID()` for single, multi-row and failed inserts on one session | DIESEL-09 |
| Schema discovery and migration tooling boundary | Proposed | Demonstrated migration run on CUBRID without Diesel's command-line tool | DIESEL-12, DIESEL-13 |
| Async support strategy | Proposed | Cancellation-safe async driver release and a feasibility spike | DIESEL-14 |
