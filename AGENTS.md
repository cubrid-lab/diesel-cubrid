# Working on diesel-cubrid

Read the PRD, feasibility findings, roadmap and local contributor guide before changing behavior. Releases start under separately authorized work items. [Development setup](docs/DEVELOPMENT_SETUP.md) lists the checks to run.

Preserve the project boundary: this is a backend for Diesel, not a separate ORM. Keep Diesel's public API and user experience. Where CUBRID cannot honor a Diesel contract, record the gap and fail explicitly.

Use only independently written code and tests based on Diesel's published documentation, versioned CUBRID documentation and observed behavior of a disposable CUBRID instance. Do not carry over the API or behavior of any other backend or ORM adapter without verifying it against real CUBRID. Do not copy source from Diesel's bundled backends; if a short adaptation is justified, record its license and attribution in the pull request.

Keep claims within the evidence in the support matrix. Separate executed checks from expected outcomes; a skipped live test is not a pass. Never replay a write whose outcome is unknown.

Apply the [organization PR review standard](https://github.com/cubrid-lab/.github/blob/main/docs/PR_REVIEW_STANDARD.md). Check the current head, applicable checks and outstanding reviews. Obtain independent review for public APIs, library code, release notes and delivery workflows. Resolve review comments before merge.

## Human-led and bounded autonomous contributions

Human-only and human-directed AI-assisted contributions are equally welcome under the existing unclaimed-work path; no agent tool or tool-specific reviewer is required.

`good first issue` and any newcomer-reserved task are exclusively for human-led contributors, including people who direct AI assistance. Autonomous agents (external or maintainer-operated) must never claim, comment on, edit, assign, relabel, close, implement, submit PRs for, or otherwise take over or bypass existing newcomer-reserved issues. There are no exceptions, even with specific maintainer authorization. Human maintainers manage any newcomer issue lifecycle; agents may discover and report new opportunities without taking ownership or touching existing newcomer-reserved issues.

External or maintainer-operated autonomous agents may participate only on explicitly authorized, narrowly scoped, non-reserved local issues with an accountable human operator and a verified GitHub assignee. Check ownership and overlapping PRs, record acceptance criteria, affected files, non-goals and stop conditions before work, and stop when scope, permission, safety or evidence is uncertain. This is not authorization for other work, workflow privileges, merge or release. Report material agent involvement, actual checks and results, omitted checks, residual risks and the extent of human verification truthfully. No evaluation score or author/self-review replaces applicable CI, independent review or required human approval; a separate agent review may satisfy an existing independent-review requirement only where local policy permits, never a required human approval.

Preserve the Diesel backend API contract, feasibility boundary, independently written tests and actual CUBRID evidence. Existing local engineering, testing, security, review and release requirements remain unchanged. Record and review actual evidence from a bounded pilot before expanding autonomous participation.
