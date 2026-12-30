# 0096 · Review the invariant and the state partition together

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#4-evidence-and-release-policy)

## Context and decision

[State impact](0094-state-impact.md) fixes one system throughout a comparison. Two systems can have different history semantics even if the formulas generated for induction are identical. For example, turning an otherwise unused constant into an event input changes the history interface.

[Review both pairs](../state-review.md) by reconstructing each manifest with the same generator as induction. Use ordinary specification comparison for claim retention and symbolic differences. Check all typed system fields separately. A system change always requires review. Keep unchanged business claims visible. A syntactically revised invariant can require review even when no weakening is found.

## Tradeoffs and migration

Retain the original file identities for [audit](0081-policy-replay.md). A formatting change alone preserves structural approval but changes the file identity. Keep the old local and Git specification-only interfaces. Both optional system flags together select the new local v1 state envelopes. The check assumes an independently protected baseline. It cannot establish the truth of the invariants, a reachable transition or reviewer identity. No new dependencies.

## Validation

Run the guide and `cargo test --locked -p parallax-cli --test state_review --test review --test policy_audit --test reviewed_replay`. Exercise a weakened invariant, a changed partition with identical obligations, a copied approval, a changed business claim, invalid event fields, unpaired flags, tampered reports, changed files, a missing solver and an exhausted budget.

[Decision 0103](0103-committed-state-review.md) permits a complete four-path selection at two Git revisions.
