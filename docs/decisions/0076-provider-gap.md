# 0076 · Separate external transfer from durable receipt

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#5i--a-transfer-without-a-local-receipt)

## Context and decision

[Recovery after a lost acknowledgement](0021-recovery.md) assumes atomic provider deduplication. That assumption cannot justify retrying a transfer when the worker's receipt and the external credit occur in separate transactions and the receiving ledger does not suppress duplicates.

Use a [single operation](../../examples/provider-gap/README.md) with fixed authorized amount, explicit preparation, external posting and a separate receipt write. Compare two reachable histories whose local state after a crash is identical. Only the second has already moved money. A deterministic choice to pay or skip based only on local state cannot succeed for both. Compare both blind choices with a worker using an authoritative posting lookup on recovery. Keep the credit output independent of the Boolean posting record. Otherwise repeating a real transfer could leave no observable change.

The safe model assumes one exclusive worker, the same stable operation identity throughout, final lookup results, no delayed settlement and no intervening external writer. A crash immediately after the transfer represents loss of the acknowledgement. This models safety only. Unresolved external status, competing writers and crash recovery inside the ledger are outside the claim. Atomic issuance, waiting, reconciliation through human review and external idempotency are different protocols.

## Independent review and validation

An independent [reviewer](0018-delegated-review.md) approved revision 1 of GAP-01 through GAP-08 and the invariant without consulting the implementation. The reviewer checked 768 combinations of Boolean states, amount boundaries and event choices. All 114 admitted combinations selected exactly one event rule and fixed the successor fields and credit. Approval covers this synthetic protocol only.

Run the example and `cargo test --locked -p parallax-engine --test provider_gap`. Require ten feasible proofs for reconciliation and exact refutations for both blind choices. Reproduce both failures from reset. Compare an independent journal across 256 four-event words at amounts zero, one, 40 and maximum u64. Append an unknown event to each word. Check all 5,120 transitions. Existing model formats, workloads, search limits, dependencies and verification policy remain unchanged.
