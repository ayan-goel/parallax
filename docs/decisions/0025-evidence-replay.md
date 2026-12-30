# 0025 · Replay conclusive model evidence

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#model-evidence-replay)

[Decision 0069](0069-cross-claim.md) checks assignments against all proofs within one model report.

[Decision 0056](0056-state-replay.md) supports the generated manifest in state invariant reports.

The verifier records SMT and concrete assignments, but rerunning the solver on arbitrary report text would trust the very artifact under inspection. Add `replay-evidence` as a separate local diagnostic. Keep the [v1 and v2 report formats](../model-format.md) unchanged. Replay accepts conclusive standalone model reports only. Embedded reports about generated specifications require the original generated input bytes.

## Checks

1. Parse a bounded, typed document. Require the emitted structure and reject duplicate keys, including escaped aliases inside dynamic witness maps. Object key ordering and whitespace are immaterial. Match the original specification and model by exact byte digest.
2. Recompile both inputs. Match engine version, target, timeout, scope, interface, full ordered manifest, feasibility and violation obligations, statuses and policy decision. Require a separate expected timeout so the report cannot select its own execution budget. Check exact local Z3 version before replay.
3. For v1 rebuild the shared SMT prefix. For v2 reconstruct each isolated prefix and cache identity using the same typed dependency analysis, and check consistency of reuse flags, counts and digest shapes. Require current identities for fresh attempts. No cache read or write is needed.
4. Check the saved feasibility assignment concretely and reproduce the full witness for each refutation. A different valid satisfying assignment may replay. The original solver's exact selection is not part of the claim.
5. Send only regenerated, byte-matched SMT to the local solver through the regular verifier session. Interpret new assignments again. Compare definitive answers, stopping at the first discrepancy or unresolved query. A contradictory definitive answer is an execution error even if the saved evidence had passed structural checks.

## Trust and limitations

The diagnostic has no release authority. Replaying a saved refutation successfully leaves the original verification failed. Agreement relies on the same compiler, encoder, interpreter and solver. There is no proof certificate. Digests bind supplied bytes without authenticating the author. A consistent replacement report or another valid assignment need not be detectable. Timing, prior cache origin, descriptive cache reasons and provenance outside the supplied files cannot be independently authenticated. A trusted external digest is needed to detect arbitrary changes to the report bytes.

Run [engine tests](../../crates/parallax-engine/tests/evidence.rs) and [CLI tests](../../crates/parallax-cli/tests/evidence.rs). Check missing and truncated artifacts, settings, duplicated fields, modified obligations, a consistent-looking false proof, a reused proof after cache removal and a reproducible counterexample.
