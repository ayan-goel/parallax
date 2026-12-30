# 0037 · Recheck optimistic refund reads at commit

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#5-roadmap)

## Decision

The [reservation protocol](0031-reservations.md) assumes atomic reservation. To isolate a common failure before a durable write, model two workers that may observe a free key and available funds concurrently. Retain one settled payment and two keys. Represent overlap as arbitrary interleavings of atomic reads and atomic commits. Each worker has one pending slot. A read grants no durable entitlement. The commit must recheck both eligibility conditions, then record the key and issue the credit atomically. Consume the slot even if either condition fails.

Serializing an entire request would hide the stale observation. Checking only available funds would still permit a duplicate on one key. Checking only the key would permit overpayment across two keys. The [example](../../examples/interleaving/README.md) demonstrates both failures with a single stale-read mutant. Keep the reservation and recovery fixtures unchanged. This adds no new schema, solver or CLI behavior.

## Scope and review

Under [delegated review](0018-delegated-review.md), an independent agent approved INT-01 through INT-08 and the invariant at revision 1. Zero marks an idle slot or unused key because accepted amounts must be positive. Staged requests never promise future affordability. A conflicting retry or competing debit must be checked against the durable state at commit. Each commit clears only its worker's slot. Widened totals preserve observable overpayments even at the maximum u64 boundary.

The proof is safety under the stated atomic steps. The model omits crashes during a commit, separate external provider transactions, cancellation, replenishment and scheduler fairness. Source code and database isolation need their own correspondence argument.

## Validation

Run the [induction, history and search commands](../../examples/interleaving/README.md#replay). Require feasibility and a conclusive result for all eight business rules and both induction obligations. Reproduce the stale failure from reset for both same-key conflicts and competition across keys. Compare both commit orders with a serial ledger. That reference can ignore the read phase for one attempt per worker because funds only decrease and committed keys never become free again. Neither a finite comparison nor an unreachable induction witness establishes a real execution schedule.
