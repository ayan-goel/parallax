# 0024 · Bounded conditional returns in restricted Rust

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#restricted-rust)

[Decision 0057](0057-rust-guards.md) extends the predicate grammar and preserves replay of the original subset.

[0015](0015-restricted-rust.md) admitted a choice between literals or a local conditional rate. A fee implementation can instead return early through a branch of its final expression, for example when the amount would earn less than one cent. Extend that grammar using the same typed model. Keep the top-level factor local separate from nested return expressions.

A return expression may be a u64 literal, a u64 parameter, a fixed lossless scale as in 0015, or an `if` with two complete return expressions. Require braces except for `else if`. A condition may be a Boolean parameter, a u64 parameter compared with a decimal literal using `>` or `>=`, or the conjunction of a Boolean parameter and such a comparison in that order. Preserve lazy evaluation with model conditionals. Compare unsigned values directly without computing a successor at the maximum value.

Bound each path to eight return conditions, including chains without nested braces. The independent 16-level delimiter and 16 KiB source limits remain. Consume each branch exactly. Check even unselected branches for invalid types, zero divisors and potentially lossy casts. Reject local statements in branch blocks, explicit return statements, arbitrary arithmetic and calls. The existing factor initialization still chooses two literals. Its condition may also use a direct comparison.

The report format stays at v1. Identify the expanded translator by the package version with `+branches.1` appended. Earlier accepted sources remain valid. [Tests](../../crates/parallax-rust/src/parse/tests.rs) check the grammar and both sides of the depth limit. [Compiled comparisons](../../crates/parallax-rust/tests/sources.rs) check the first discounted cent and the volume threshold. Use the [fee guide](../fees.md) to reproduce the successful case and run the [differential suite](../../crates/parallax-rust/tests/differential.rs) for 90 boundary combinations and 2,048 seeded assignments per variant.
