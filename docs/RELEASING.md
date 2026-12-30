# Releasing

**Status: blocked.** Nothing is published and no version is tagged. The `cubrid-client` and `cubrid-protocol` crates, which this crate needs, are not on crates.io (checked 2026-12-29).

This page lists what has to be true before a version is published. The maintainer (@yeongseon) accepted the list on 2026-12-30 in [#31](https://github.com/cubrid-lab/diesel-cubrid/pull/31). It does not authorize a release. A maintainer starts each release as its own work item.

## What stops a publication today

| Block | What happens |
|---|---|
| `publish = false` in `Cargo.toml` | Cargo refuses to publish. |
| The driver is a git dependency without a version | `cargo package` stops with "all dependencies must have a version specified when packaging". |
| The driver is not on crates.io | With a version added, `cargo package` stops with "no matching package named `cubrid-client` found". |

Do not work around these. In particular, do not give the git dependency a version as well: Cargo removes the git part when it packs the crate, so users would get another driver than the one that was tested.

## Preconditions

All of them have to be true for the same commit, the candidate.

| # | Precondition | How to check |
|---:|---|---|
| 1 | `cubrid-protocol` and `cubrid-client` are on crates.io, published by the maintainers of [cubrid-rs](https://github.com/cubrid-lab/cubrid-rs) under its [release policy](https://github.com/cubrid-lab/cubrid-rs/blob/main/docs/RELEASE_POLICY.md). | The page of each crate names the repository and the owners. |
| 2 | `Cargo.toml` takes both from crates.io, without `git` and `rev`. | `grep 'git+' Cargo.lock` finds nothing. |
| 3 | The version follows the [rules for versions](SUPPORT_MATRIX.md#versions), and a release note lists changes, limits and the versions that were tested. `publish = false` is gone. | Review of the candidate |
| 4 | Each CI job passes on the candidate: offline, clean consumer, live and first-use guide. | The live jobs report the server build and how many tests passed. A skipped job is not a pass. |
| 5 | The packed crate builds. | `cargo package` with the declared Rust version. Change `scripts/check_consumer.sh` to use the unpacked `.crate` file instead of a copy of its files, and run it. |
| 6 | The [support matrix](SUPPORT_MATRIX.md) names only what CI ran on the candidate: Diesel, driver, Rust and server builds. What was not run, such as TLS today, is named as not run. | Compare it with the job summaries. |
| 7 | The README and the [first-use guide](GETTING_STARTED.md) install the crate from crates.io instead of git. | Review of the candidate. The guide job cannot install it from there before the publication: change `scripts/run_guide.sh` to use the unpacked `.crate` file of precondition 5. Step 3 below repeats the guide with the published version. |
| 8 | The candidate had an independent review, as [AGENTS.md](../AGENTS.md) asks for release notes and public APIs, and a maintainer approved its commit and its release note in writing. | Links in the release work item |

## Order

1. Merge the candidate.
2. Tag exactly that commit, then publish from the tag. Never move a tag, and never publish the same version from another commit.
3. Install the published version in a new project and run the first-use guide with it.
4. Publish the release note with links to the CI runs.

No workflow in this repository publishes, and it needs no registry token.
