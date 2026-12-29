# 0020 · One settlement before refunds

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#5b--settlement-delivery)

The [two-key ledger](0019-ledger.md) assumes available funds. To check delivery order, distinguish the expected amount from the funds actually available. For one known payment, the first matching positive notification makes the expected amount available exactly once. Rejecting conflicts before settlement lets a valid notification arrive later. Ignoring them afterward protects durable records. An expected amount of zero leaves the payment unfunded.

No event queue or implicit retries exist. Reject a premature refund and leave the key free. Buffering would require storage, ordering rules and another decision about when the pending work runs. A request can succeed on redelivery. Two competing valid amounts can have different winners in different orders.

Retain the original ledger fixture so its existing assumptions and claims remain independently reproducible. The new example uses ordinary model and system v1. It assumes authenticated events associated with one payment, serialized atomic delivery and durable state. It covers neither partial settlement nor proof of delivery, crash recovery or external processor behavior.

Check the [worked history and tests](../../examples/settlement/README.md) for these rules. Duplicate funding must be detectable even if a later request never arrives.

An independent agent approved SET-01 through SET-11 and the system invariant at revision 1 under [0018](0018-delegated-review.md). Notice and refund cases partition all admitted events. The reviewer checked case selection over 1,560 boundary combinations. The guard predicate agrees with the induction hypothesis.
