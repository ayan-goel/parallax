# 0071 · Challenge every replacement proof at each prior violation

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#agent-workflow)

## Context and decision

[Within-report consistency](0069-cross-claim.md) sees samples from one verification. A new model may receive different feasibility assignments. An earlier failure of B can directly disprove the replacement's claim A even if the replacement satisfies B at that input. Checking the outcome of B alone can miss the conflict.

Use all observations already computed when replaying each original counterexample on the replacement. Keep a set of challenged IDs across these observations. Use the same guard and assertion rules as verification. A false guard imposes no obligation. An undefined guard or an active false or undefined assertion contradicts a claimed proof. Apply this test to every proven replacement claim, including advisory entries. Preserve both model reports and each original diagnosis. An observed issue in a claim already refuted by the replacement solver is an ordinary finding. A contradiction takes precedence with exit 3.

## Compatibility and validation

Apply this rule to both live repair classification and [strategy replay](0070-strategy-replay.md). No additional solver or provider call, binding change, altered approval or report migration. The per-witness `repaired` field continues to describe its original ID alone. A previously accepted contradictory report now fails replay. This step cannot detect an issue at an input outside the evaluated set.

Run `cargo test --locked -p parallax-cli --test cross_claim --test strategy_audit --test agents` and `cargo test --locked -p parallax-engine --lib strategy::`. A controlled solver double supplies false as every replacement feasibility sample. At true the original B failure resolves and A fails. The original behavior returned 0. Require exit 3 on the repair and its audit even when both nested audits independently pass. Retain ordinary Z3 regression cases where the replacement reports the second failure itself.

[Decision 0100](0100-repair-samples.md) checks all observed assignments in both directions, including fresh replay samples.
