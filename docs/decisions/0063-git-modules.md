# 0063 · Check module changes under one committed caller

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#multiple-call-dependency-discovery)

[Decision 0083](0083-committed-callers.md) checks both committed Rust callers during module discovery.

## Context and decision

[Assembly](0045-graph-assembly.md) expands named modules without keeping file identities. Comparing working copies loses the connection between evidence and commits. Reading the proposed caller could allow the change under review to weaken its own requirements or replace a contract.

[Compare committed modules](../assembly.md#compare-committed-modules) using the [local Git reader](0030-git-revisions.md). Resolve the selections once, sharing the result for identical selectors. Supply the caller, bindings, ordered calls, contract pins and requirements exclusively from the base. Permit a complete replacement set of module paths for the candidate. Map sites to modules by typed contract identity. A rename can preserve evidence even if every argument position changes. Read and hash regular blobs from the selected trees without checkout. Keep both physical paths and typed contract identities so a reviewer can trace multiple affected sites back to one change.

Require complete assembly on both sides before attempting [fresh discovery](0032-discovery.md). A missing module or stale contract is a selection error. Treating it as a deleted dependency would conceal the gap. Rerun every site and each permitted caller check without a cache. Preserve the distinction between a completed diagnostic and a passing candidate.

## Tradeoffs and compatibility

The command compares implementations under fixed policy. It deliberately ignores edits to candidate wiring, including caller implementation changes. Review those separately. Inferring a filesystem rename or scanning arbitrary Rust could select the wrong module. Explicit lists avoid heuristics and require caller knowledge of the module layout. Exact local objects, paths, wiring, verifier and Git metadata must be trusted. Hashes do not establish authorship.

New JSON target `git_dependency_discovery` v1. Keep the existing Git limits, model and graph formats, dependencies and exit policies. Each side may name 1–16 modules. No automatic fetching, solver reuse, hosted publication or repository-wide coverage. No migration.

## Validation

Run `cargo test --locked -p parallax-cli --test revisions --test assembly --test discover` and the release example. Require all twelve outcomes on a five-site graph to match after an explicit rename and path permutation. Check a shared broken cap, both caller blocks, candidate policy substitution, dirty and untracked files, stale contracts, incomplete selections, excessive paths, unavailable Git and exhausted budgets.
