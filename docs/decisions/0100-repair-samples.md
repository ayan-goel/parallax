# 0100 · Recheck both models at every observed repair input

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#4-evidence-and-release-policy)

## Context and decision

[Original counterexamples](0071-repair-consistency.md) alone can miss another useful input. In a controlled solver-double test both original violations used false. The edit resolved them both. An original guard sample used true, which disproved a replacement claim the double had marked proven. Real Z3 found the violation directly.

Use the [split consistency mechanism](0099-split-consistency.md) for model repairs. Evaluate every original assignment on the replacement and every proposed assignment on the original. Recompute outputs using the model whose proof is under examination. Comparing output values directly would wrongly reject intentional changes. Reject a contradiction of any proven claim with exit 3. Keep the old per-witness diagnoses so individual repairs stay visible when a different claim fails.

## Cost and compatibility

This adds local interpretation and no new solver calls. The auditor applies the same checks to validated historical inputs and to fresh assignments that may differ from the originals. Preserve the report schemas, one-binding rule and exact input checks. Contradictory historical suggestions cannot pass a new audit. This comparison does not cover unobserved inputs independently of the solver.

## Validation

Run `cargo test --locked -p parallax-cli --test cross_claim --test strategy_audit --test state_strategy --test state_advice --test agents` and the engine strategy tests. Test a feasibility sample absent from the original diagnoses, a replacement assignment that disproves a prior proof and a fresh replay assignment that reveals an inconsistency. Confirm the valid fee and state repairs still pass.
