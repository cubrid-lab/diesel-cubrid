# Decision record index

A maintainer records the decision date, context, options, tradeoffs and evidence before marking an entry accepted. Replaced decisions remain discoverable. Only entries with a date are decided. Where evidence exists, the last column links it.

| Decision awaiting evidence | State | Required evidence | Work item | Evidence and what the code does |
|---|---|---|---|---|
| Opt into Diesel's unstable third-party backend API and pin one Diesel minor | Proposed | A compile-only backend skeleton on the pinned Diesel version; a written upgrade procedure for each Diesel minor | DIESEL-01 | [Contract and upgrade checklist](../BACKEND_CONTRACT.md). Pins `~2.4.1`. |
| Bind parameters: typed driver binding or escaped interpolation | Proposed | Live proof of the driver's binding path, or an adversarial escaping test set, for every supported type | DIESEL-03 | [Bound values](../TYPES.md#how-values-are-bound). Uses typed driver binding only. |
| Dedicated CUBRID SQL dialect instead of reusing another backend's SQL generation | Proposed | Evidence matrix of accepted and rejected statements on a live server | DIESEL-02 | [Dialect evidence](../DIALECT_EVIDENCE.md). Uses an own dialect. |
| Transaction manager with savepoint rollback but no savepoint release | Proposed | Live savepoint behavior including nesting, failure and reuse after rollback | DIESEL-07 | `tests/live/transactions.rs`, [summary](../SUPPORT_MATRIX.md#transactions). A nested commit sends nothing. |
| Generated key retrieval without `RETURNING` | Proposed | Live behavior of `LAST_INSERT_ID()` for single, multi-row and failed inserts on one session | DIESEL-09 | [Generated keys](../GENERATED_KEYS.md). Offers `last_insert_id`. |
| Upsert: reject Diesel's functions or translate them | Accepted, 2026-12-30 ([#24](https://github.com/cubrid-lab/diesel-cubrid/pull/24)) | Live behavior of `ON DUPLICATE KEY UPDATE` with one and with several unique keys, and its row counts | DIESEL-17 | [Upsert](../UPSERT.md). Rejects them at compile time. |
| Schema discovery and migration tooling boundary | Proposed | Demonstrated migration run on CUBRID without Diesel's command-line tool | DIESEL-12, DIESEL-13 | Migrations: [summary](../SUPPORT_MATRIX.md#migrations). Schema discovery: [two catalog queries](../SCHEMA.md) and no helper, as a recommendation. |
| Async support strategy | Deferred, 2026-12-30 ([#21](https://github.com/cubrid-lab/diesel-cubrid/pull/21)) | Cancellation-safe async driver release and a feasibility spike | DIESEL-14 | [Assessment](../ASYNC.md) from the source, without a spike. |
