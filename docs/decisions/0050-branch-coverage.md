# 0050 · Check branch diagnostics against compiled return paths

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Decision

Use a [synthetic path probe](../../crates/parallax-rust/tests/branch_differential.rs) with distinct numeric return values at five leaves. It borrows the fee example's signature solely to exercise the [restricted Rust frontend](0015-restricted-rust.md). Two reachable comparisons have the same spelling. Locate the second using its [v2 source span](0041-expression-spans.md), change only that comparison and inspect both versions. Evaluate each leaf's reported path using independently specified predicates. Require exactly one selected leaf and agreement between its marker, the translated result and the compiled function for each revision.

Random assignments alone rarely reach the exact boundary of an edited branch. Nine paired inputs exercise every leaf on each side, including an exact amount threshold, the outer threshold and its neighbors, membership disabled, zero, the maximum unsigned volume and its predecessor. Three additional compiled assignments exercise a fixed scale with the largest possible product of two u64 operands widened to u128. The unconditional product shares one physical location across both factor choices.

## Evaluation and limits

All [admitted predicates](0024-branch-returns.md) are total. To distinguish a lazy right operand from strict Boolean evaluation, inject a division by zero only into a copy of the translated model. Compare it with a strict conjunction on both values of the left operand. This is a model test. The Rust frontend must reject partial arithmetic in a lazy operand, a failing eager local, a zero divisor and potentially truncating scales, even inside an unreachable arm. Rejections must produce no model, solver report, compiler record or compiled observations.

The markers distinguish these particular return paths. They do not establish translation correctness for other inputs or prove a fee policy. No source forms, runtime dependencies, release decisions or report formats change. No migration is required.

## Validation

Run `cargo test --locked -p parallax-rust --test branch_differential --test differential --test inspection_spans --test sources` with Z3, Rust 1.88 and a native linker. The neighboring suites also cover seeded inputs, source locations and solver-generated compiled witnesses.
