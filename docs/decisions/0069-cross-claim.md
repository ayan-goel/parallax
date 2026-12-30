# 0069 · Check every proof against the assignments already in the run

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#4-evidence-and-release-policy)

[Decision 0071](0071-repair-consistency.md) checks every replacement proof on the original counterexamples.

## Context

A deliberately inconsistent solver double can label A proven under one assignment and expose a direct violation of A in the feasibility sample for B. Checking only the claim that requested each assignment allowed a passing decision. The same contradiction could survive a warm cache hit or a replay with different satisfying assignments. The regression uses a synthetic solver response. It does not demonstrate a defect in Z3.

## Decision

Use the complete interpreter observations already available for every successfully evaluated assignment in a model run. Record the challenged claim and query indices when a guard is undefined or a true guard has a false or undefined assertion. A false guard imposes no constraint. Check both feasibility and violation assignments, including feasibility samples actually restored from a proof store. Forced lookups that do not enter the report remain outside this pass.

Reconcile after checking the whole manifest, independent of claim order. For each contradicted proof, preserve its queries and attach a witness regenerated from the first conflicting assignment in manifest and query order. Record the supplying ID and purpose, mark the proof as an infrastructure error and return exit 3. Preserve all other outcomes. A sample can veto an inconsistent proof. It cannot establish a proof, replace the claim's own check or make an unresolved claim eligible.

For approved keys in a cache run, use the existing [quarantine protocol](0026-store-coordination.md), including the original and current input digests. Record which other query exposed the conflict. The cache counters describe actual work and may include a rejected hit. A marker blocks later use and publication. Another process can have read a proof before reconciliation completes. A directory that fails to seal a conflict must be retired.

For [evidence replay](0025-evidence-replay.md), first check all saved assignments against every recorded proof. Reject an internally inconsistent report with exit 2 before invoking the solver. A fresh assignment contradicting a recorded proof produces exit 3. Audits never alter the proof store.

## Tradeoffs, migration and validation

Checking only one assignment per proof or stopping at the first failure would miss evidence. The extra scan examines up to 128 observations per assignment without additional solver calls. Retain indices until reconciliation and recompute concrete points only on conflict. The rule applies within a single model report. It cannot detect a fault at an input never observed. It does not link unrelated stages or revitalize old evidence.

Keep v1 and v2 shapes, key derivation and budgets unchanged. Previously accepted contradictory evidence can now fail. Run `cargo test --locked -p parallax-cli --test cross_claim --test cache --test cold_conflict --test evidence` and the engine evidence and cache tests. Cover both claim orders, a guard that is false or undefined, a refutation of another ID, warm samples in both roles, quarantine across invocations and inconsistent old versus fresh assignments. Use the [finance evaluation](../financial-evaluation.md) for the real-solver regression.
