# 0089 · Select a protected graph and a committed Rust source tree

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#multiple-call-dependency-discovery)

## Context and decision

A local [graph source report](0087-graph-sources.md) binds file contents but cannot tell a reviewer which Git tree supplied them. [Module discovery](0083-committed-callers.md) tracks changes in modeled bodies. A proposal can instead change only a Rust implementation. To review that case, hold the complete graph fixed at the chosen base and select the caller and all restricted helpers from one candidate commit.

Use the existing read-only object reader and resolve identical selectors only once. Do not check out the candidate or infer paths after renames. Require one explicit file per contract. Include the commit, repository-relative path, blob and content digest for every file and escape workflow delimiters in emitted JSON. [Replay](0088-graph-sources-replay.md) reconstructs all identities from independent arguments before running verification.

## Tradeoffs and migration

The optional Git pair selects v2 check and replay envelopes. Local v1 remains unchanged. No fallback between modes or to untracked files. The same compiler restrictions and site checks apply. The reviewer still controls base selection and which files represent the helpers. New behavior outside the protected graph requires separate review. No dependency, checkout, network access or change to release policy.

## Validation

Run the [committed example](../graph-sources.md#check-a-candidate-commit-under-a-protected-graph) and `cargo test --locked -p parallax-cli --test revisions --test graph_sources`. Cover an incompatible candidate policy, renamed faulty cap, dirty files, moved ref, untracked file, absent Git, altered object identity and identical bytes at another path or commit. Verify v1 replay cannot silently accept a Git report.
