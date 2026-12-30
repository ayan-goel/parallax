# 0041 · Locate source expressions and branch conditions

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

[Decision 0073](0073-inspection-inputs.md) adds input-specific inspection v3.

## Context

[Inspection v1](0027-agent-workflow.md) locates arithmetic operators, but matching two occurrences of an identical comparison by value is ambiguous. [Conditional returns](0024-branch-returns.md) also permit several scales under different guards. Lowering reverses comparison operands, introduces a false literal for short-circuiting and can duplicate a product when its factor is a local. Walking the translated model alone would lose physical source identity.

## Decision

Add [inspection v2](../expression-spans.md) behind `inspect-rust --spans`. Preserve the v1 default and the [restricted grammar](0015-restricted-rust.md). First complete the ordinary v1 inspection. Only then traverse the original function with the existing syn 2 dependency's `full` and `printing` features, using proc-macro2 span locations. This second pass costs parsing time and adds compiled syntax support. It avoids maintaining another handwritten parser or changing the translator. It never grants access to compilation or verification. Reject unsupported nodes and mismatched comparison or product locations.

Report half-open source ranges in original UTF-8 bytes and one-based line and column positions. Give expressions report-local indices and record the enclosing guard indices with their required truth values. This represents nested branches and the lazy right operand of `&&` without asserting path feasibility. Associate comparisons and products with the existing observations by operator position. Keep both scales on an unconditional product whose local factor has two alternatives. No evidence, release policy or source comparison format changes.

## Validation and migration

No migration is required. Opt in only for consumers of v2. Run `cargo test --locked -p parallax-rust --test inspection_spans` and the [worked command](../expression-spans.md). Exercise repeated conditions, nested and chained branches, Unicode in comments, tabs, CRLF, a changed comparison, shared products and invalid casts. Require the same v1 fields and rejection behavior. The diagnostic establishes neither an executable path nor equivalence after editing.
