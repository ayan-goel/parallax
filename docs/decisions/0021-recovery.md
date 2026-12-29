# 0021 · Recovery after a lost acknowledgement

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#5c--recovery-across-a-lost-acknowledgement)

Isolate one payment key to check a gap in the [settlement example](0020-settlement.md), which assumes atomic delivery. Splitting the entire ledger into concurrent workers would mix ordering, shared funds and external atomicity. Instead take one stable operation and fixed amount. Persist intent before sending and completion after acknowledgement. Retain the provider's durable receipt separately from the local volatile acknowledgement.

Assume that a provider transaction atomically checks the key, records it and credits the fixed amount on a first send. A replay returns the same success without moving funds. Once a crash loses the acknowledgement, another send can safely recover it. A provider without this guarantee could pay twice even with the same visible Boolean receipt. This is a safety argument under explicit provider semantics. No bound on crashes, availability or eventual processing is proved.

Use [the two models](../../examples/recovery/README.md) with the same claims, history and invariant. Require a reproduced credit difference after a lost acknowledgement while both induction obligations still hold. No engine or schema migration is needed.

Under [0018](0018-delegated-review.md) an independent agent approved REC-01 through REC-08 and the invariant at revision 1 for this synthetic recovery protocol. The reviewer checked all Boolean states at amounts zero, one and maximum with action codes 0 through 4 and maximum. Each of the 66 admitted combinations selected exactly one intended action rule.
