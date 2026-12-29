# 0011 · Diffstone and continuous verification

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#5-roadmap)

## Context and decision

The project needs a distinct name and a clear purpose across industries. Diffstone takes its name from the software diff under review. Use one name for the repository, executable and Rust package family. Keep the current three-crate structure and the fee example. Payments remain the first application.

This revises the roadmap in [0008](0008-finance.md). The next question is which guarantees an edit affects. First predict that impact alongside complete verification runs. Then review requirement differences and approvals. Only then evaluate opt-in reuse of proven results. The [acceptance tests](../incremental-verification.md) separate those steps. Source comparison remains milestone 3.

## Alternatives and tradeoffs

A display-only rename would leave conflicting package names and replay commands. Renaming the packages together means existing shell scripts and imports need a one-time update. Keeping a single binary avoids maintaining two interfaces.

Starting with automated drafting alone leaves changes to the target hard to see. Starting with a cache would allow a dependency mistake to influence a release. Running all queries during the diagnostic stage preserves the existing decision at the cost of deferring any speed benefit. The [draft reviewer](../agents.md) remains optional.

## Migration

The last snapshot before the rename is `5c2a860`. Existing clones can set their remote and rebuild from the repository root.

```sh
git remote set-url origin https://github.com/ayan-goel/diffstone.git
cargo build --locked --release
./target/release/diffstone doctor
```

Use `diffstone` in shell scripts, generated replay commands and CI. Update Cargo dependencies to `diffstone-engine` and `diffstone-agents` and Rust imports to `diffstone_engine` and `diffstone_agents`. The binary package is `diffstone-cli`. Keep generated reports in the ignored `diffstone-out/` directory. Existing v1 evidence needs no conversion. No compatibility executable is installed.

## Validation

Run the [workspace checks](../development.md), exercise all four CLI paths with mocked provider access, compare both fee reports against the previous build apart from variable timing and valid witness choices, and check that replay commands invoke the renamed executable. Review the remote, CI status and repository visibility after the rename.
