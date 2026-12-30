# 0095 · Bind isolated induction proofs to the exact system

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#4-evidence-and-release-policy)

## Context and decision

[State impact](0094-state-impact.md) identified nine independent claims on the receipt cleanup change. A pilot compared 45 ordinary induction checks with independent cached and forced checks on the same expanded manifests across five synthetic families. Every ordered claim outcome agreed. Across 30 changed cases the isolated model store saved 306 of 660 query invocations. The pilot excluded expansion from the model command timings. Use the end-to-end benchmark for timing claims.

Adding a store to [induction](../state-replay.md#reuse-proofs-under-one-fixed-system) must not let a model report supply a proof across an unrelated state partition. Scope every isolated identity by encoding the tuple `("parallax-state-v2", system_sha256, original_key_material)` as JSON before hashing. Supply the digest from the caller's system bytes, including on replay. Never accept that digest from cached evidence. Preserve the exact existing key encoding for ordinary models and callers.

Use the same private store, feasibility replay, conflict quarantine, budget checks and per-claim provenance as for [model reuse](0014-local-reuse.md). Require v2 outer and inner versions together, regenerate all claims and check all isolated queries afresh on audit. Store history v3 already retains the exact system, inputs and report. Keep the existing comparison boundary for verification settings.

## Tradeoffs and migration

Opt in with `--cache-dir`. Ordinary induction and existing reports stay v1. Cached runs require every input and the generated manifest to fit the replay limits. Formatting-only system edits invalidate hits conservatively. No new provider, schema for user models, trust in external writers or claim of independent proof certification. [State replay](0056-state-replay.md) and [state history](0066-state-history.md) now also accept complete isolated reports.

## Validation

Run the guide and `cargo test --locked -p parallax-cli --test induction_cache --test induction_replay --test state_history`. Check forced and ordinary verification, cold and warm caches, repeated violations, changed system bytes, cross-mode substitution, pending approval, invalid budgets, altered records and replay without storage. Run the model, graph, cold conflict and cross-claim regression tests too.

[The end-to-end measurement](../state-cache.md) uses a separate three-mode comparison over the existing state cases in finance v2.
