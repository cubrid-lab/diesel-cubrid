# Working on diesel-cubrid

Read the PRD, feasibility findings, roadmap and local contributor guide before changing behavior. This planning baseline contains documents only. Implementation, tests, CI and releases start under separately authorized work items.

Preserve the project boundary: this is a backend for Diesel, not a separate ORM. Keep Diesel's public API and user experience. Where CUBRID cannot honor a Diesel contract, record the gap and fail explicitly.

Use only independently written code and tests based on Diesel's published documentation, versioned CUBRID documentation and observed behavior of a disposable CUBRID instance. Do not carry over the API or behavior of any other backend or ORM adapter without verifying it against real CUBRID. Do not copy source from Diesel's bundled backends; if a short adaptation is justified, record its license and attribution in the pull request.

Keep claims within the evidence in the support matrix. Separate executed checks from expected outcomes; a skipped live test is not a pass. Never replay a write whose outcome is unknown.

Apply the [organization PR review standard](https://github.com/cubrid-lab/.github/blob/main/docs/PR_REVIEW_STANDARD.md). Check the current head, applicable checks and outstanding reviews. Obtain independent review for public APIs, library code, release notes and delivery workflows. Resolve review comments before merge.
