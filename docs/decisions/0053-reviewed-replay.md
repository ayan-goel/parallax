# 0053 · Replay retained reviews before verification evidence

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#model-evidence-replay)

[Model](0025-evidence-replay.md) and [compiled](0038-source-replay.md) audits deliberately reject unfamiliar wrappers. Extracting a nested proof would hide a deleted baseline review or a substituted approval. Trusting the wrapper to select its own policy would let a proposed change remove a required check.

Extend `replay-evidence` with the original review flags. Require a separately selected baseline for retained reviews, check the exact record against the reviewed inputs and revalidate any [signature](0052-signed-approval.md) against the current protected policy. Reject incompatible options before reading files. Rebuild the entire retained review, which has no changed semantic obligations or solver timings. Reject blocked reviews and compare the wrapper and decision before crediting the existing nested audit.

Prefer current authorization to an archival claim about identity at an unverified time. An expired or replaced policy therefore stops a signed replay. Retain the historical check time only if it falls in the active policy window and does not postdate replay. Operators must protect the clock, flags and policy against rollback.

Existing input formats, dependencies and plain audits stay unchanged. The new diagnostic is `reviewed_evidence_replay` v1. A reproduced violation is a successful audit with a failing saved decision. Run the [guide](../reviewed-replay.md), the [signature demo](../signed-approvals.md#try-a-disposable-example) and `cargo test --locked -p parallax-cli --test reviewed_replay --test signed_approval`. Cover missing and forged reviews, signature downgrades, revocation, stale policy, cached results, mismatched compiled observations, file failures and invalid flag combinations.
