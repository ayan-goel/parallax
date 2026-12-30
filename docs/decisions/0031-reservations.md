# 0031 · Reserve funds before issuing two recoverable refunds

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#5e--shared-reservations)

The [settlement example](0020-settlement.md) pays in one step. The [recovery example](0021-recovery.md) separates intent from payment for one key. Together they leave a question open. Can two pending refunds claim the same available funds while neither provider receipt exists?

## Decision

Use a new [synthetic fixture](../../examples/reservations/README.md) with two stable keys scoped to one payment. A positive amount permanently commits funds to its key. Zero means unused. Never release a commitment at completion. Recover a lost acknowledgement by repeating dispatch with the same identity and amount. Assume the provider atomically checks a durable receipt, pays once on first use and records that payment. This assumption must be justified separately in any real integration.

A ledger using only the amount already paid admits overlapping commitments in excess of the original payment. Derive capacity from both commitments instead. The independent cumulative counter `refunded` records the sum of observed credits. Use widened u128 totals so adding three u64 amounts cannot wrap at the reservation boundary and a faulty duplicate remains observable even near the limit.

Require commitments to fit within settled funds and settlement to imply a positive payment. Issuance requires a reservation. Completion requires issuance. An acknowledgement implies issuance without completion. The counter must equal the sum of issued amounts, including after a crash. That invariant alone permits an unissued reservation to vanish. Check preservation of the durable records on a crash separately.

## Limits and validation

Keep the existing fixtures and v1 formats unchanged. All modeled events are atomic and serial. This establishes safety under interleaving and interruption between events. It does not establish concurrent storage correctness, carrier delivery, eventual completion, cancellation semantics or a real payment guarantee. No engine or dependency change is needed.

Run the linked example's commands. Require feasible guards, base and transition proofs, exact first failures for all three faults, and agreement with the reference interpreter at zero, exact remaining capacity and maximum amounts.

Under [delegated review](0018-delegated-review.md), the independent lead agent reviewed and approved RSV-01 through RSV-12 and the system invariant at revision 1. The reviewer checked the distinction between first dispatch and replay, preservation of pending records on rejection and crash, the empty reset, and widened limits on commitments and actual payments. Approval covers the synthetic protocol only.
