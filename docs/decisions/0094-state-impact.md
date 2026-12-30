# 0094 · Explain changes to reset and transition proofs

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#4-evidence-and-release-policy)

## Context and decision

Business claims alone omit generated initialization and preservation checks. A change to receipt cleanup can invalidate an induction step while leaving the reset proof untouched. [State impact](../incremental-verification.md#find-affected-state-guarantees) builds the two manifests using the same expansion as the induction checker. Pass both through the existing [impact analysis](0012-impact.md) with no cached evidence. Preserve each original specification identity and the common system identity in a dedicated diagnostic.

## Tradeoffs and compatibility

A single system avoids comparing different state partitions as if the assumptions had stayed fixed. Requiring a common system deliberately excludes invariant revisions. The caller may still select a different business specification. Keep the original model-only output and exit behavior. State mode adds a v1 envelope and incurs two complete solver runs. No new dependency, release authority or actual evidence reuse.

## Validation

Run the example and `cargo test --locked -p parallax-cli --test impact --test state_impact --test state_strategy`. Compare identities, claims and outcomes against two separate induction checks. Exercise cleanup, reset, changed approval, draft invariant, exhausted budget and unavailable solver.
