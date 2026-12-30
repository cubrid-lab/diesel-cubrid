# Incremental 0.x roadmap

Each row is one independently scoped work item. Keys are planning references; the GitHub issue number is in the issue column. Start with evidence and resolve dependencies before assigning implementation. Rank is the recommended sequence among eligible items; high priority can remain blocked.

| Rank | Work item | Issue | Priority | Size | Requires |
|---:|---|---|---|---|---|
| 1 | DIESEL-01 — research: prove the Diesel third-party backend contract on one pinned minor | #1 | high | M | None |
| 2 | DIESEL-02 — research: verify the CUBRID SQL dialect surface Diesel depends on | #2 | high | M | None |
| 3 | DIESEL-03 — research: decide the bind-parameter strategy and its safety evidence | #3 | high | M | DIESEL-01; [cubrid-rs#73](https://github.com/cubrid-lab/cubrid-rs/issues/73) |
| 4 | DIESEL-04 — feat: implement the CUBRID backend, dialect and query builder | #4 | high | M | DIESEL-01, DIESEL-02 |
| 5 | DIESEL-05 — feat: map Diesel SQL types to CUBRID types and driver values | #5 | high | L | DIESEL-03, DIESEL-04; [cubrid-rs#73](https://github.com/cubrid-lab/cubrid-rs/issues/73) |
| 6 | DIESEL-06 — feat: implement the synchronous CubridConnection on cubrid-client | #6 | high | L | DIESEL-04, DIESEL-05; [cubrid-rs#37](https://github.com/cubrid-lab/cubrid-rs/issues/37); [cubrid-rs#61](https://github.com/cubrid-lab/cubrid-rs/issues/61) |
| 7 | DIESEL-07 — feat: transactions and savepoints with a CUBRID transaction manager | #7 | high | M | DIESEL-06; [cubrid-rs#52](https://github.com/cubrid-lab/cubrid-rs/issues/52) |
| 8 | DIESEL-08 — feat: map CUBRID errors to Diesel database error kinds | #8 | medium | M | DIESEL-06 |
| 9 | DIESEL-09 — feat: retrieve generated identifiers without RETURNING | #9 | high | M | DIESEL-06 |
| 10 | DIESEL-10 — test: verify core CRUD against live CUBRID 11.4 | #10 | high | L | DIESEL-06, DIESEL-07, DIESEL-09 |
| 11 | DIESEL-11 — feat: integrate R2D2 pooling for CubridConnection | #11 | medium | S | DIESEL-06; [cubrid-rs#61](https://github.com/cubrid-lab/cubrid-rs/issues/61) |
| 12 | DIESEL-12 — research: describe schema metadata and table! declaration support | #12 | medium | M | DIESEL-05 |
| 13 | DIESEL-13 — feat: support Diesel migrations on CUBRID | #13 | medium | M | DIESEL-06, DIESEL-07 |
| 14 | DIESEL-14 — research: assess asynchronous Diesel support | #14 | low | M | DIESEL-10; [cubrid-rs#62](https://github.com/cubrid-lab/cubrid-rs/issues/62); [cubrid-rs#60](https://github.com/cubrid-lab/cubrid-rs/issues/60); [cubrid-rs#74](https://github.com/cubrid-lab/cubrid-rs/issues/74) |
| 15 | DIESEL-15 — chore: qualify packaging, Rust floor and release gates | #15 | medium | M | DIESEL-10, DIESEL-11; [cubrid-rs#37](https://github.com/cubrid-lab/cubrid-rs/issues/37); [cubrid-rs#33](https://github.com/cubrid-lab/cubrid-rs/issues/33) |
| 16 | DIESEL-16 — docs: write the installation and first-use guide | #16 | medium | S | DIESEL-10 |
| 17 | DIESEL-17 — research: decide Diesel upsert support for CUBRID | #17 | low | M | DIESEL-04, DIESEL-10 |
| 18 | DIESEL-18 — research: audit type fidelity for NUMERIC, timezone, JSON, collection and LOB types | #18 | medium | L | DIESEL-05 |

Release decisions belong to this repository. Select a small verified slice per 0.x release; no API-freeze or 1.0 commitment. No Diesel minor, CUBRID version or Rust version is supported until it has been built and run. Publication waits for the `cubrid-rs` crates to be published and for the other [release preconditions](docs/RELEASING.md).

[Feasibility findings](docs/FEASIBILITY.md) · [Compatibility](docs/SUPPORT_MATRIX.md)
