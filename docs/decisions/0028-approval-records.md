# 0028 · Bind independent review to exact files

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#approval)

[Delegated review](0018-delegated-review.md) permits an independent agent to approve requirements. A copied flag provides no evidence of which implementation was reviewed. Add an optional record that pins the entire model and manifest. Preserve the [trusted baseline comparison](0013-review.md) for semantic changes across revisions.

## Review procedure

An independent reviewer should compare every claim, scope, assumption, guard, definition, input, observation and revision with the intended rule. Put assumptions that must be covered in the manifest. Review the final bytes including approval flags. Compute the identities locally and write the rationale in a separately protected record. Identity computation can run on a draft and grants no approval.

```sh
parallax approval-identity --spec examples/fees/spec.json --model examples/fees/correct.json
parallax verify --spec examples/fees/spec.json --model examples/fees/correct.json \
  --approval-record examples/agents/approval.json --format json
```

The [synthetic v1 record](../../examples/agents/approval.json) names the legacy fixture revision as origin and an independent reviewing agent. It includes a nonblank rationale, `spec_sha256` and `source_sha256`. Here source means the exact model file. The second digest does not cover Rust code, informal documents, annotations or external state. Each file is capped at 1 MiB. The handle alphabet is ASCII letters, digits and `._-@:/+`, with at least one letter or digit. Trim whitespace and ignore case before enforcing distinct roles.

## Trust and migration

Supply the record from a protected source outside the proposal author's control. Anyone who can replace all three files can forge a matching record. Handles cannot detect aliases or authenticate a person or agent. This format provides no signature, revocation, date or freshness service. The example in the same checkout is for demonstration only.

Exact-byte comparison deliberately invalidates the record on formatting changes, unused definition edits and changes to the model alone. Per-claim normalization could preserve more approvals but would require additional rules for shared assumptions. An independent reviewer must evaluate changed files and issue a replacement. Existing commands without the flag retain their previous behavior. The CLI never sets approval flags.

## Validation

The gate checks the same bytes that verification consumes, before baseline comparison, solver access and proof reuse. Require a typed, nonempty manifest with every claim approved, including advisory claims. Mismatch exits 2, file errors exit 3. A successful check leaves the full verification policy in force. JSON target `approved_model` wraps the receipt, optional baseline review and nested verification. A blocked gate leaves verification null. Use the nested conclusive model report for evidence replay.

Run `cargo test --locked -p parallax-engine --lib approval::` and `cargo test --locked -p parallax-cli --test approval`. Replace the model with `examples/fees/threshold.json` to exercise a digest mismatch before solver lookup.

[Decision 0052](0052-signed-approval.md) adds an optional detached signature and protected policy without changing trusted v1 record validation.
