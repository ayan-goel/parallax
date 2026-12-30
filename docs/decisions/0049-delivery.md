# 0049 · Separate dispatch, provider delivery and local confirmation

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#5-roadmap)

The [fixed-amount recovery protocol](0021-recovery.md) handles a lost acknowledgement. The [reservation model](0031-reservations.md) handles competing keys. Both couple issuance to acknowledgement. A reply for an earlier attempt can arrive while a retry is still in transit. In the [new example](../../examples/delivery/README.md) the client also supplies conflicting amounts for one key.

## Decision

Persist the first eligible amount before dispatch. Treat one queued message as independent of local crashes and completion. Repeated dispatches of the same amount coalesce while the slot is occupied. Delivery consumes the message. Assume the provider checks its durable per-key receipt, records the first amount and emits the first credit atomically. Separate reply and completion events allow a crash before either. A reply can set the local acknowledgement only when its amount matches the positive receipt for this operation. Invalid replies cannot revoke a good acknowledgement.

A Boolean issued flag alone would hide an incorrect amount. Keep the durable intent, queued amount, receipt and completion amount as separate u64 observations. The [invariant](../../examples/delivery/system.json) connects them and bounds intent by settled funds. The [requirements](../../examples/delivery/spec.json) also constrain every event's credit. Otherwise a duplicated side effect could leave all stored records unchanged.

An independent reviewing agent approved DLV-01 through DLV-09 and the invariant at revision 1 under [delegated review](0018-delegated-review.md). Accepted amounts are positive, making zero unambiguous as an absent record. The first durable intent fixes the amount for transit and the provider. Local crashes preserve the receipt that prevents another payment, even after local completion. Only a matching acknowledgement permits completion.

## Scope and validation

This model assumes a fixed authenticated key, one settled payment, atomic events and a reliable provider receipt. It cannot establish message authenticity, transactional correctness inside a provider, unbounded queue behavior, fairness or eventual delivery. No database implementation or distributed service is verified. The existing model and system v1 formats, limits, commands and dependencies are unchanged.

Run the [worked commands](../../examples/delivery/README.md#reproduce-the-result). Require feasible guards, both induction obligations and reachable first failures for all three faulty models. The [journal test](../../crates/parallax-engine/tests/delivery.rs) inserts a crash at each of 16 boundaries for 16 combinations of payment and request amounts, including zero and u64 maximum. It checks all 4,096 transitions and sums actual credits in u128. A separate history exercises a delayed duplicate after completion.
