# 0039 · Reconstruct single-call evidence before accepting replay

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#model-evidence-replay)

## Decision

A [single-call report](0016-composition.md) depends on generated models, prerequisite policy and sometimes a more precise second attempt. A fresh final decision alone could agree even when the saved abstract witness was removed or an illegal assumption was introduced. Extend [model replay](0025-evidence-replay.md) by reconstructing the same stages from the original inputs. Keep the v1 `single_call_contract` wire format and obligation identity unchanged. Add a `single_call_evidence_replay` v1 diagnostic. No migration or additional dependency is required.

1. Reject duplicate JSON keys and wrong file identities. Use the expected budget and refinement choice from the invocation. Never execute solver text supplied by a report.
2. Rebuild and audit the fresh callee and call-site checks. On a failed prerequisite recover the complete list of blocked claims, including review flags and order. Forbid downstream results in this case.
3. After two passing prerequisites reconstruct the abstract model and its obligation identity using the exact contract and caller digests, regenerated model and specification digests, engine, solver and timeout. Only this stage can contain v2 cache evidence. Recheck every claim locally.
4. Require inlining exactly when refinement was requested and the audited abstract decision was failure. Preserve both attempts. Recompute the wrapper decision, diagnostic, exit, stage selection and blocked entries with the same policy as verification. Reject extra or omitted fields.

A report can replay consistently even if the original comparison failed or an abstract violation remained unresolved. Each attempted stage needs fully conclusive model evidence. Reproducing a stage still trusts the current lowering, compiler, solver and interpreter. An internally consistent alternate witness may reproduce successfully. The audit cannot authenticate the original author or historical cache.

## Validation

Run `cargo test --locked -p parallax-engine --test composition --test composition_evidence` and the [worked examples](../composition-replay.md). Exercise blocked callers, changed input bytes, reused proofs after cache removal, duplicate nested fields, altered assignments and obligations, both refinement outcomes and mismatched settings.
