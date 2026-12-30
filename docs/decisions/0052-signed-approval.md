# 0052 · Authenticate an exact approval under a protected policy

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#approval)

[Decision 0053](0053-reviewed-replay.md) extends replay to reviewed reports.

An unprotected [v1 record](0028-approval-records.md) allows any writer to name an independent reviewer. Keep that format for trusted workflows. Add an opt-in [detached signature check](../signed-approvals.md) with a locally selected, time-bounded and revocable role policy. A self-supplied key would leave the identity assertion in the hands of the proposed change.

Use the CLI dependency `ed25519-dalek` 2.2 with strict signature verification. Do not introduce signature logic into the model engine. Use a domain-separated message containing exact policy and review digests, so policy rotation, role reassignment and any change to a reviewed file require a new signature. Preserve the existing proof and baseline policies. The same validated bytes feed solver and cache operations. Allow repeat checks of the same reviewed revision. Keep private keys outside the verifier.

The operator controls current policy distribution and the local clock. Detect identical keys or normalized role names. The operator must prevent aliases with multiple keys, protect trusted flags and prevent old policies from being restored. There is no remote key discovery, timestamp authority, transparency log, one-use counter or protection against a compromised reviewer. No production trust root ships with the product.

No unsigned report changes. The optional signed report has target `signed_model` v1 and keeps reviewer authorization separate from verification. Exercise the [synthetic example](../signed-approvals.md#try-a-disposable-example) and `cargo test --locked -p parallax-cli --test approval --test signed_approval`. Check expired, revoked and not-yet-active authority, duplicate roles or keys, replacement of a record, changed project or revision, wrong signature, invalid flags and preservation of proof failures.
