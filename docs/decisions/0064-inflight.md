# 0064 · Distinguish two refunds with matching amounts

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#5h--two-in-flight-keys)

## Context and decision

[Shared reservations](0031-reservations.md) couple issuance and acknowledgement. [Delayed delivery](0049-delivery.md) separates them for one key. Neither can distinguish a reply for A arriving at B when both reservations have the same amount. A receipt and a matching amount are insufficient evidence of identity.

Use [two coalescing slots](../../examples/inflight/README.md), one per stable operation. Reserve and queue atomically. Each delivery selects a slot. The provider records each key at most once, atomically with its credit. The local worker can receive an independently identified reply. Acknowledgement requires the same key, a durable receipt, the same positive amount and unfinished work. A crash loses both acknowledgements. A late duplicate can remain queued even after completion. Keeping separate observed credits prevents a duplicate side effect from hiding behind unchanged receipt bits.

The invariant requires the widened sum of commitments to fit the payment. A slot or receipt requires a reservation. Completion requires issuance. Acknowledgement requires issuance without completion. The model uses subtraction for remaining capacity, which is defined on this admitted domain. Per-event rules separately constrain all successor fields, including preservation of a pending request on the other key. Reset and induction alone cannot prevent misdirected replies.

## Scope and review

An [independent reviewer](0018-delegated-review.md) approved FLT-01 through FLT-13 and the invariant at revision 1 before checking the implementation. The reviewer checked both key selections, equal amounts, preservation on rejection, outstanding duplicates after completion, crash behavior and full-width arithmetic. Approval covers only this synthetic serial protocol, with authenticated reply identities and an atomic provider operation. It does not establish provider transactional behavior, message authenticity, fairness or eventual delivery.

Retain existing fixtures, search limits, financial evaluation v1, model and report versions. No migration or dependencies. Independent queues per retry or non-atomic payment and receipt writes would require a different event model.

## Validation

Run the example and `cargo test --locked -p parallax-engine --test inflight`. Require all 15 proofs for the safe model and a replayed refutation for each failed obligation in four single-binding mutations. Require separate histories from reset. An independent journal tracks spendable funds and actual credits over eight amount combinations, both reservation orders, both delivery orders and 16 crash positions. The resulting 512 histories cover 8,192 transitions, including zero, exact capacity and maximum unsigned amounts. These finite comparisons complement the induction proof.
