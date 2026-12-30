# 0079 · Separate a timeout from final rejection

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#5j--settlement-after-a-timeout)

## Context and decision

The [separate receipt example](0076-provider-gap.md) permits a new payment when an authoritative lookup says no transfer can settle. A timeout alone provides no such information. A refund retried under a different transfer ID can pay twice even when each ID settles at most once.

Give [one refund](../../examples/late-settlement/README.md) two attempt IDs, a primary and a single retry. Keep each attempt unused, pending, settled or finally declined. Preserve a timeout marker independently of any terminal result. Permit the retry only after definitive primary decline. This excludes both double settlement and double exposure before payment. Never infer finality from a timer. A rule suppressing all retries after a timeout can preserve the cap but reject a legitimate submission after final decline.

## Scope and review

An independent [reviewer](0018-delegated-review.md) approved revision 1 of LATE-01 through LATE-11 and the invariant before seeing the implementation or solver results. The review checked 360 valid transitions including zero and maximum amounts, terminal outcome conflicts and the two sample histories. The provider enforces irreversible final outcomes per attempt. Events are serialized, atomic and durable. If the provider can reverse a decline or settle twice on one ID the argument does not apply. An unresolved primary can block the retry forever.

Keep the other fixtures, financial corpus v1, state and report schemas, dependencies and search limits unchanged. No migration.

## Validation

Run the example and `cargo test --locked -p parallax-engine --test late_settlement`. Require 13 feasible proofs and distinct refutations for the early and stalled models. Compare an independent journal across 13 prefixes, four amounts and every pair of eight action choices, or 3,328 histories. Include both settlement orders on the unsafe attempt, widened totals at u64 maximum, and the three-event failure before any money moves. Check the declined case separately because the bounded alphabet intentionally contains no decline action.
