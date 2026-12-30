# 0059 · Preserve advisor evidence on file errors and pending approvals

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#agent-workflow)

[Decision 0060](0060-advice-input-errors.md) distinguishes local model advice input errors from provider failures.

## Context

An unavailable recording stopped [model advice](0027-agent-workflow.md) before verification. A [session](0036-agent-session.md) file error discarded an existing verification. Both returned only stderr. In [Rust advice](0058-rust-advice.md), the release decision could suppress replay even when all solver results had compiled confirmation. A required draft alone can make a release incomplete.

## Decision

Run model verification before reading the selected reply. Once a baseline exists, report file errors as v1 advice JSON with exit 3, the original findings, a diagnostic and null advice and check. Keep the existing exit 2 request for an absent session reply in a valid directory. Never switch providers on error. This costs a fresh check even for an unreadable recording. Checking files first would leave the caller without the evidence needed to diagnose the original failure.

For a Rust replacement, use the individual compiled outcomes to decide whether to replay prior violations. Require every outcome to be proven or refuted. Keep the existing source, compiler, interpreter and proof checks. A missing approval leaves the release decision incomplete and the diagnostic at exit 2. Never treat successful replay as approval. Retain the approved required target restriction. Skip replay on inconclusive evidence or execution failure.

## Compatibility and validation

No new dependencies or version changes. Callers that assumed empty stdout on file errors should read the [advice report](../agents.md#check-advice-against-the-original-requirements) after exit 3 when available. An unreadable manifest or model can still prevent creating a report. [Rust advice](../rust-advice.md#interpret-the-result) may include witnesses on exit 2.

Run `cargo test --locked -p parallax-cli --test session --test rust_advice` and `cargo test --locked -p parallax-rust --lib repair::`. Cover a missing recording, invalid directory, oversized reply, missing approval on FEE-02 after repairing FEE-01, a draft target and an unknown replacement outcome.
