# 0099 · Challenge split proofs with assignments from either stage

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#4-evidence-and-release-policy)

## Context and decision

The [strategy checker](0027-agent-workflow.md) checks the original claims and the proposed cases independently. Comparing only the selected target outcome misses evidence about another original claim. A controlled solver double reported an original proof of `not out` after sampling only false. A generated case then demonstrated true on the identity model. The old split diagnostic returned success. Real Z3 refuted the original claim.

Evaluate every available feasibility and violation assignment under the other manifest on the same model. Challenge all proofs, including coverage, even when the original target is unrelated to the conflict. A false assertion under an active guard, an undefined active assertion or an undefined guard contradicts a proof. Return exit 3 on contradiction. Keep the original and generated reports visible. No inference from samples alone can establish a proof.

## Cost and compatibility

Compile each opposite manifest once for these checks and retain challenged claim IDs. Stream [saved and freshly chosen replay assignments](0070-strategy-replay.md) through the same evaluator. No extra solver queries, extra provider calls, cache writes or schema changes. A previously successful diagnostic with inconsistent evidence can now fail replay. The ordinary and stateful strategy paths share this behavior.

## Validation

Run `cargo test --locked -p parallax-cli --test cross_claim --test strategy_audit --test state_strategy --test state_advice` and the engine strategy tests. Test a case sample challenging an unrelated original proof, an original assignment exposing a false coverage proof and an alternate replay assignment as the only evidence of a contradiction. Use real Z3 for the standard split, guarded cases and invariant examples.
