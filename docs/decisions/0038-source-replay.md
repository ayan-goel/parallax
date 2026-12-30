# 0038 · Audit compiled source evidence

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#evidence-contract)

[Decision 0057](0057-rust-guards.md) covers the first two Rust frontends. [Decision 0067](0067-chained-guards.md) adds the third.

[Decision 0053](0053-reviewed-replay.md) extends replay to reviewed reports.

[Source comparison](0015-restricted-rust.md) emits a generated model and compiled observations. An audit of just the nested proof would miss a substituted source function, changed compiler flags or a forged observation. Repeating the comparison and comparing raw reports would also reject valid evidence when Z3 chooses a different satisfying assignment.

Extend [model replay](0025-evidence-replay.md) with a mutually exclusive source input mode. Limit it to standalone `restricted_rust` v1 reports with conclusive v1 model results. Require exact original spec and source bytes. Regenerate source metadata and the model, then replay solver obligations with the original timeout supplied by the caller. Reconstruct the harness from parsed source and the original validated, normalized assignments. Require exact compiler identity, flags, harness digest, observation order and values. Recompute the outer policy verdict. Reject extra fields including review and revision wrappers. They require their own evidence checks.

No input format migration or new dependencies. The diagnostic emits `source_evidence_replay` v1. It has no release authority. The trusted base still includes the frontend, solver, interpreter, compiler and local tools. A compatible compiler is necessary even if a report contains only proofs. The report digest identifies bytes and does not authenticate their origin.

Run the [guide](../source-replay.md) and `cargo test --locked -p parallax-cli --test source_evidence` for passing and refuted pairs, altered source and nested evidence, forged source outcomes, compiler failures and invalid wrappers.
