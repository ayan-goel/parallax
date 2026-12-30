# 0057 · Check unsigned selection and exclusion guards in Rust

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

[Decision 0067](0067-chained-guards.md) extends the grammar for fresh checks and retains this version for replay.

## Context

The [conditional grammar](0024-branch-returns.md) could express the test for a merchant discount but rejected an equivalent [exclusion test](../../examples/fees/exclusions.rs). Requiring an engineer to rewrite it for verification would change the source under review.

## Decision

Allow an unsigned parameter on the left of `>`, `>=`, `<`, `<=`, `==` or `!=` and one unsuffixed decimal u64 literal on the right. Allow a Boolean parameter, optionally negated once, alone or followed by one `&&` or `||` and one unsigned comparison. Use this rule in return branches and top-level factor choices. Keep the existing depth, arithmetic, lexical and totality limits. Reject bitwise complement of integers, chained operators, casts in guards, calls, extra locals and unsupported subexpressions even when unreachable.

Use unsigned comparisons without offsetting an endpoint. Reverse operands for greater-than comparisons. Lower inequality to negated equality. Preserve Rust's short-circuit evaluation with conditional expressions. The model's strict conjunction and disjunction would evaluate both operands. Preserve physical operators in [inspection](../expression-spans.md) and mark an OR right operand as requiring its complete left operand to be false.

## Compatibility

Keep source report v1. Use frontend `0.1.0+guards.1` on all fresh comparisons. [Source replay](0038-source-replay.md) can reconstruct `0.1.0+branches.1` reports only when both inputs pass the narrower grammar. Unknown versions still fail. A version tag does not authenticate a report. Keep [history](0043-source-history.md) comparisons separate across this settings change. No migration or dependency change. Existing inspection versions have new operator values and two additional expression kinds.

## Validation

Run the [worked example](../fees.md#an-exclusion-guard) and `cargo test --locked -p parallax-rust`. The [differential tests](../../crates/parallax-rust/tests/predicate_differential.rs) check four compiled functions on 120 boundary combinations and 2,048 assignments from seed 20261230. A model-only partial right operand distinguishes lazy OR from strict evaluation. Negative compiled probes demonstrate eager and selected division failures and observable truncation. The frontend must reject each. [Rejection tests](../../crates/parallax-rust/tests/guard_rejections.rs) check invalid input through all four source paths. [Replay tests](../../crates/parallax-rust/tests/guard_replay.rs) check both versions and reproduce a one-operator regression at the exact threshold.
