# 0102 · Prepare one evaluator per translation

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#4-evidence-and-release-policy)

## Context and decision

The [Rust repair consistency check](0101-rust-repair-samples.md) can interpret hundreds of points under two translations. The one-shot evaluator resolves names and type-checks the entire model for every point. In a local stress probe with 128 claims, six terms per assertion and 512 distinct inputs, the median for two sets of one-shot evaluations was about 195 ms. The five-claim probe took less than a millisecond.

Introduce `parallax_engine::eval::Evaluator` with a private compiled program and an immutable specification reference. Resolve each translation once for the batch. Validate all input values on each call and allocate independent values, outputs and claim observations. The ordered interface takes the exact specification order. The named interface rejects missing and extra names. Keep the single-assignment function and its input diagnostic order.

Use this interface for regular source comparison, source evidence replay and cross-revision checks of suggested Rust repairs. Preserve all compiler inputs, observations, original per-violation evidence and rejection paths. No reuse of assignments, solver decisions or computed outputs across calls. Failed source preflight still cannot start a compiler.

## Tradeoffs and migration

Retaining one program per translation uses memory throughout the batch. No additional dependencies, wire format or CLI change. No change to the trusted parser or proof policy. These measurements isolate concrete interpretation. They cannot establish a speedup of a complete verifier invocation.

## Validation

Run `cargo test --locked -p parallax-engine --lib eval::`, the Rust comparison, repair and replay tests and `cargo run --locked --release -p parallax-engine --example measure_evaluation`. The [measurement](../../crates/parallax-engine/examples/measure_evaluation.rs) checks every output and observation for two different caps. Compare a named one-shot evaluation to prepared ordered inputs. Alternate the order over twelve repetitions. Include construction of both evaluators in each prepared timing. The tests also check invalid numbers, Boolean syntax, named and ordered input errors and recovery on the next input.

The paired example on Linux x86-64 with Rust 1.88 gave the following medians on 2026-12-30. Use the within-run comparison. The earlier stress probe used different models and ran under different load.

| Claims | Terms per assertion | Inputs per model | One-shot ms | Prepared ms |
| ---: | ---: | ---: | ---: | ---: |
| 5 | 1 | 8 | 0.061 | 0.025 |
| 32 | 4 | 64 | 2.619 | 0.880 |
| 128 | 1 | 256 | 22.819 | 9.069 |
| 128 | 6 | 512 | 92.628 | 29.813 |
