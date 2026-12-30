# 0090 · Retire a refund receipt only after closure and drainage

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#5k--outstanding-retries-and-receipt-retirement)

## Context and decision

The [single-slot delivery model](0049-delivery.md) coalesces retransmissions and retains the provider receipt indefinitely. The [new protocol](../../examples/receipt-retirement/README.md) tracks an exact u64 count of identical copies for one key. It allows a cleanup event to retire a receipt once no new sends are possible and every queued copy has been consumed. An empty queue alone cannot exclude a future send. Closure alone says nothing about copies already in flight.

Use an independent permanent journal bit to state the once-only property. Require each positive credit to update that bit. The operational model cannot use it to decide whether to pay. Both faulty retirement policies discard the receipt before any second credit, violating the receipt rule and invariant preservation. An additional observed credit later in the trace illustrates the cost of leaving the admitted state domain.

## Scope and review

An independent [reviewer](0018-delegated-review.md) approved RET-01 through RET-09 and the revision 1 invariant before seeing the implementation or solver results. Review covered 960 boundary assignments, including 294 valid cases. Queue guards partition valid operations, including zero and maximum count. Closure permits outstanding copies to drain while preventing new sends. The journal survives retirement.

The model assumes serialized atomic events, an authoritative count of all copies and no key reuse. Arbitrary delays are permitted. No time threshold, real distributed snapshot, hidden retransmission or progress guarantee is justified. Existing schemas, release settings, limits and benchmark inventories remain unchanged.

## Validation

Run the example and `cargo test --locked -p parallax-engine --test receipt_retirement`. Require eleven feasible proofs, reproduce both faults from reset and audit all 66 queries. Compare 800 histories against an independent queue and credit journal. Include maximum queue depth, widened sums at the maximum amount, disabled actions and a check that operational bindings cannot read either journal value.
