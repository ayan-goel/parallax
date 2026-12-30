# 0098 · Compare committed models under one protected policy

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#4-evidence-and-release-policy)

## Context and decision

Local impact analysis accepts files selected by the caller. Reviewing a change across commits by copying models into a checkout risks mixing uncommitted edits with candidate policy. Use [immutable Git reads](0030-git-revisions.md) for [both models](../incremental-verification.md#compare-models-at-two-git-revisions). The trusted base owns the specification, original implementation and optional state system. Resolve both selectors before reading any blobs and read an identical selector only once.

Apply the base policy unchanged to both fresh runs. For state models expand it once to include both induction goals. Retain the existing dependency projection and exit precedence. Record the Git identities separately from the model and expanded specification digests. Escape workflow command delimiters when rendering committed values.

## Tradeoffs and migration

Keep historical local impact formats. Optional Git selection adds a dedicated v1 wrapper. An intentional policy change needs separate review because the candidate cannot supply replacement requirements in this mode. Paths are explicit and no arbitrary dependencies are inferred. No new library, checkout, proof reuse or release permission.

## Validation

Run the examples and `cargo test --locked -p parallax-cli --test revisions --test impact --test state_impact`. Compare complete claim results against local inputs after an explicit rename. Cover uncommitted changes, untracked replacements, candidate policy substitution, invalid paths, conflicting flags, missing Git and zero solver budget.
