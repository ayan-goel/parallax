# 0101 · Challenge edited Rust proofs at all observed inputs

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#4-evidence-and-release-policy)

## Context and decision

The [compiled repair check](0068-rust-advice-replay.md) runs the edited candidate on the original violations. A separate original feasibility assignment can expose a faulty edit even when those violations disappear. With a controlled solver double and a real compiler, swapping `x >= 1` for `x < 1` corrected the failing input 1 for a rule requiring zero. The same edit broke input 0. The double marked the replacement proven despite the available contrary input.

Apply the [two-model consistency rule](0100-repair-samples.md) to the translated Rust pairs. Retain the compiled violation batch and its baseline output check. Additionally interpret all distinct observed assignments under both translations. On audit include both validated stored inputs and inputs supplied by the fresh queries. A contradiction of any proof returns 3. A value change alone does not imply a contradiction.

## Tradeoffs and compatibility

The extra observations require local interpretation only. Do not count them as compiled replays. Up to two queries per claim, 128 claims, 16 parameters, two revisions and two rounds bound the replay input set. Do not use the collected data until both audits succeed. The model replay observer accepts input values only. It cannot choose a query, a state namespace or a compiler option. Existing Rust and advice formats and compiler commands stay unchanged. A conflicting report that once replayed can now fail.

## Validation

Run `cargo test --locked -p parallax-cli --test cross_claim --test rust_advice --test rust_advice_audit --test source_evidence` and `cargo test --locked -p parallax-rust --lib repair::`. Check both the compiled original feasibility sample and a different sample returned only during audit, plus ordinary successful and unresolved repairs under real Z3.
