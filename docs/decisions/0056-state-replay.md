# 0056 · Rebuild induction obligations for evidence replay

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#model-evidence-replay)

[Decision 0066](0066-state-history.md) adds v3 snapshots for complete induction proofs.

The [induction wrapper](0017-induction.md) carries the supplied system and a proof over an expanded specification. Replaying that proof alone could overlook an edited invariant, invalid state-to-output mapping or missing original claim. Comparing raw bytes against a new proof would reject legitimate alternate solver assignments.

Add `--system FILE` to model replay. Reuse the same typed expansion function as `induct`. Check the three input digests, complete system, version and outer verdict. Require exactly the emitted fresh v1 model report. Use the [model auditor](0025-evidence-replay.md) to check every original and generated claim, feasibility example, violation witness and solver query. Refuse review flags and other target types in this mode.

The `state_evidence_replay` v1 diagnostic separates the saved decision from consistency. It cannot establish reachability, independently certify the translation or authorize release. The ordinary replay size bound applies to the regenerated specification, so expansion can put a near-limit manifest beyond replay support. No new dependencies, migration or change to induction semantics or saved reports.

Run the [refund example](../state-replay.md), `cargo test --locked -p parallax-cli --test induction_replay` and `cargo test --locked -p parallax-engine --test system`. Check a correct transition, duplicate credit, invalid reset, modified system with a matching updated digest, removed obligations, duplicate fields, missing solver and wrong target options.

[Decision 0095](0095-state-cache.md) adds replay of system-bound isolated proofs without consulting the store.
