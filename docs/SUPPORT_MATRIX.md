# Compatibility

Status: planned. Verified Diesel versions, CUBRID versions, Rust versions and released packages: none. Record server and broker build, `cubrid-rs` revision, Diesel version, Rust toolchain and OS for each live capability.

| Dimension | Target under evaluation | Verified |
|---|---|---|
| Diesel | 2.4 minor (pinned; one minor per release) | No |
| CUBRID server | 11.4 first; other versions only after execution | No |
| Rust | at least 1.88 (Diesel 2.4.1 floor); confirm by building | No |
| Driver | `cubrid-client` from cubrid-rs (unpublished; git revision pin during development) | No |

| Capability | State | Evidence needed |
|---|---|---|
| Backend and dialect | Planned | DIESEL-01, DIESEL-02, DIESEL-04 |
| Types | Planned | DIESEL-05, DIESEL-18 |
| Connection, CRUD | Planned | DIESEL-06, DIESEL-10 |
| Transactions and savepoints | Planned | DIESEL-07 |
| Errors, generated keys | Planned | DIESEL-08, DIESEL-09 |
| Pooling | Planned | DIESEL-11 |
| Schema metadata, migrations | Planned | DIESEL-12, DIESEL-13 |
| Async | Not started | DIESEL-14 |

During 0.x, document incompatible changes before release; use a minor increment for breaking changes and a patch for compatible fixes. Record any Rust floor increase, Diesel minor change and the last compatible version. Publication to crates.io requires published dependencies and a clean-consumer build with the declared Rust version.
