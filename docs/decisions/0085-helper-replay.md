# 0085 · Replay individual Rust helper checks

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#multiple-call-dependency-discovery)

## Context and decision

A valid model report alone cannot authenticate the selected site or the outer compiled observations in [a helper comparison](0084-rust-helper.md). Running a second comparison can produce different valid witnesses. Bind the exact input bytes, site, frontend and typed identities first, then audit the regenerated obligations with the supplied timeout. Reconstruct every observation in order from the validated assignments, including an undefined modeled result. Compile the restricted helper again with locally selected flags and check the compiler, harness and outputs.

## Tradeoffs and migration

[The optional audit](../rust-helper.md#audit-a-saved-helper-check) accepts complete v1 checks and emits a separate rust_helper_replay v1 record. It requires matching tools and fresh work. It does not attest to the origin of the report or authorize a release. A reproduced failure or pending approval remains visible in the original exit code. Inconclusive solver runs and missing observations cannot support an audit. No new dependency or change to the live format.

## Validation

Run the guide and `cargo test --locked -p parallax-cli --test helper --test source_evidence`. Exercise a valid source, a one-cent failure, an unapproved contract, missing tools, changed budgets and inputs, duplicate keys, malformed reports and substituted compiler, obligation or observation fields.
