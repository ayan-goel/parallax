# 0019 · Two keys, one shared refund limit

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#5a--two-durable-refund-keys)

Extend the [single-key example](../../examples/refunds/README.md) with [two explicit keys](../../examples/ledger/README.md). A single processed bit cannot distinguish a duplicate from the first request on the other key. Independent per-key limits would let both keys consume the full payment.

Keep flags and recorded amounts to expose inconsistent writes. Use widened reference sums and checked machine arithmetic in the candidate. Two named records suffice to exercise interference without adding arrays to the language. Coverage is limited to two keys. No engine, schema or dependency change is required.

An independent agent [reviewed](0018-delegated-review.md) LED-01 through LED-08 and the system invariant at revision 1 for this synthetic example. The admitted states agree across the guards and induction predicate. Used keys, valid unused requests and invalid unused requests partition all admitted events. Together with movement, isolation and definedness they fix every successor. Approval covers one settled payment and atomic serial requests only.

Run the linked example's tests and release commands. Keep the seven faulty calculations as test mutations to avoid maintaining seven copies of the ledger. Require a solver witness and a separate trace from reset for each fault. An induction counterexample alone need not be reachable.
