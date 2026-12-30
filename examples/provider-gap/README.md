# A refund between a transfer and its receipt

A worker prepares a 40-cent refund, transfers the money, then writes a receipt in a separate transaction. A crash can occur on either side of the transfer. On restart the durable local record says only that the refund was prepared. Should the worker pay again?

## Event contract

One stable operation key names one fixed unsigned 64-bit amount in whole cents. A positive amount is already authorized. Zero never creates a refund. There is one exclusive worker and no other writer. Reset all five Boolean fields to false.

- `prepared` and `receipt` are durable local records. Preparation survives completion.
- `fresh` is volatile permission to make the first transfer without a lookup. `ack` is volatile confirmation of a completed transfer pending a local receipt.
- `posted` is the external ledger's durable observation of at least one settled transfer for this key. A second transfer could move money again without changing that bit. Measure actual movement with the separate `credit` output.

| Action | Atomic event |
| --- | --- |
| 0 | Prepare a positive, previously unprepared refund and set fresh permission. Repeated preparations do nothing. |
| 1 | Attempt a prepared refund only when it has neither acknowledgement nor receipt. Issue the amount once if unpaid, otherwise issue zero. Consume permission, ensure the external posting and set acknowledgement. |
| 2 | Record a durable receipt only on acknowledgement and clear that acknowledgement. |
| 3 | Crash. Clear fresh permission and acknowledgement only. |
| Other | Do nothing. |

Each event affects only the named fields. Disabled events preserve everything. Only an unpaid transfer can emit a positive credit. A transfer and the durable local receipt are separate events. An immediate crash after transfer represents losing the reply before it can be recorded. During recovery the correct worker queries the external ledger by key. Assume the result is final and accurate, earlier transfers cannot settle later, and no other worker can act between lookup and transfer. The ledger does not suppress duplicate transfers. The protocol does not establish safety with stale reads, outstanding requests, overlapping workers or partial transfers. No eventual completion guarantee follows.

## Compare the crash points

At restart the worker sees `prepared=true`, `fresh=false`, `ack=false` and `receipt=false` in both histories. The external ledger differs. Retry must pay 40 cents in [the first history](before.json) and zero in [the second](after.json).

| Recovery policy | Crash before transfer | Crash after transfer | Refuted obligations |
| --- | ---: | ---: | --- |
| [Check the final posting](reconcile.json) | 40 cents | 40 cents | None |
| [Retry unconditionally](retry.json) | 40 cents | 80 cents | GAP-04 |
| [Assume already paid](skip.json) | 0 cents | 40 cents | GAP-03, IND-STEP |

The table gives cumulative credits. No single decision based solely on these four local fields can choose the right payment in both histories. This is limited to the modeled choices and observables. A real worker might instead wait for further evidence.

The duplicate payment leaves every stored flag consistent, so the invariant alone misses it. The skipped payment creates a false acknowledgement. The next step writes a receipt without a posting, but that step already starts outside the invariant. The first failure is the acknowledgement.

## Reproduce

Run in Bash with the release binary, Z3 and jq on PATH.

```bash
set -eu
d=examples/provider-gap
work=$(mktemp -d)
for m in reconcile retry skip; do
  args=(--spec "$d/spec.json" --model "$d/$m.json" --system "$d/system.json" --format json)
  status=0
  parallax induct "${args[@]}" > "$work/$m.json" || status=$?
  if [ "$m" = reconcile ]; then test "$status" = 0; else test "$status" = 1; fi
  echo "$m"
  jq '[.report.results[] | select(.outcome != "proven") | .id]' "$work/$m.json"
  parallax replay-evidence "${args[@]}" --report "$work/$m.json" |
    jq '{saved_decision, queries: .model_audit.queries_replayed}'
  parallax search "${args[@]}" --alphabet "$d/alphabet.json" --depth 5 |
    jq '{status, histories_checked, history}'
  for h in before after; do
    parallax trace "${args[@]}" --history "$d/$h.json" |
      jq '[.steps[].evaluation.outputs.credit | tonumber] | add'
  done
done
```

Each [audit](../../docs/state-replay.md) repeats 20 queries. The safe model proves eight protocol claims and both induction obligations. Search exhausts 1,365 histories including reset. Blind retry fails on history 115 with actions 0, 1, 3, 1. Blindly skipping fails on history 35 with actions 0, 3, 1. These are shortest counterexamples over the supplied event alphabet at 40 cents. Search and replay have no release authority. See [decision 0076](../../docs/decisions/0076-provider-gap.md).
