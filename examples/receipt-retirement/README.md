# When can a refund receipt be retired?

An authorized refund for 40 cents can have several requests in transit under the same key. The provider uses a receipt to suppress duplicate payments. When can it safely discard that receipt?

## Event contract

Use one stable key and a fixed amount in whole u64 cents. Zero disables the refund. Requests are identical. Every accepted send adds exactly one copy to an exact, durable count of all messages in transit. Every delivery consumes exactly one copy. Only the sender can introduce copies. No spontaneous duplicates, loss, later key reuse or invisible work are allowed. Events are serialized and atomic across this abstract system. The retirement event can observe an authoritative, simultaneous view of closure and queue depth. No liveness or real distributed coordination guarantee follows.

At reset, the queue is empty and all flags are false. The provider retains a receipt after the first credit. Closing the sender permanently blocks new work but need not drain queued requests. An independent journal bit `issued` records whether any positive credit has ever been emitted. It is not an input to payment or cleanup decisions.

| Action | Effect |
| --- | --- |
| 0 | Queue one request for a positive amount if the sender is open and the count is below u64 maximum. Even after payment the open sender can retry. |
| 1 | Deliver one pending copy. With no receipt, issue exactly the authorized amount and store the receipt. With a receipt, pay nothing. |
| 2 | Close the sender if the provider has recorded payment. Keep every queued copy. |
| 3 | Retire the receipt if the sender is closed and the queue is empty. Preserve the journal. |
| Other | Ignore. |

Disabled events preserve the full state and pay nothing. An accepted event changes only the named fields and the journal when it first pays. The credit must always be zero after issuance.

The [backlog](backlog.json) queues twice, delivers once and closes. A cleanup request arrives before the duplicate. The [open queue](open.json) drains completely but the sender remains open through cleanup and retries later. Both histories finish with another cleanup after closure and drainage. The safe outcome in each is one 40-cent payment, a closed sender and no remaining receipt.

## Reproduce premature cleanup

Run from the repository root in Bash with the release binary, Z3 and jq on PATH.

```bash
set -eu
d=examples/receipt-retirement
work=$(mktemp -d)
for m in safe closed-only empty-only; do
  args=(--spec "$d/spec.json" --system "$d/system.json" --model "$d/$m.json" --format json)
  status=0
  parallax induct "${args[@]}" > "$work/$m.json" || status=$?
  if [ "$m" = safe ]; then test "$status" = 0; else test "$status" = 1; fi
  echo "$m"
  jq '[.report.results[] | select(.outcome != "proven") | .id]' "$work/$m.json"
  parallax replay-evidence "${args[@]}" --report "$work/$m.json" |
    jq -e '.exit_code == 0 and .model_audit.queries_replayed == 22'
  for h in backlog open; do
    parallax trace "${args[@]}" --history "$d/$h.json" --reduce |
      jq '{failure_event, paid: ([.original.steps[].evaluation.outputs.credit | tonumber] | add)}'
  done
  parallax search "${args[@]}" --alphabet "$d/alphabet.json" --depth 5 |
    jq '{status, histories_checked, history}'
done
```

Read the [business rules](spec.json) and [invariant](system.json) together. The safe policy must prove all nine requirements and both induction checks. For each shortcut the first failing event removes a receipt and emits zero credit. RET-05 and IND-STEP expose the loss. The second payment occurs later, outside the invariant assumed by RET-09. Use the full original trace to see it.

| Retirement condition | Backlog total | Open queue total | First failing prefix in search |
| --- | ---: | ---: | --- |
| [Closed and empty](safe.json) | 40 | 40 | None through depth five |
| [Closed alone](closed-only.json) | 80 | 40 | Send, send, deliver, close, retire |
| [Empty alone](empty-only.json) | 40 | 80 | Send, deliver, retire |

Search covers 1,365 histories for the safe model over [four actions](alphabet.json), counting reset. The examples use small amounts so the jq sum is exact. The [tests](../../crates/parallax-engine/tests/receipt_retirement.rs) use wider sums at u64 maximum and compare with a separate queue and credit journal. This model cannot justify a time limit for retaining receipts in an external system. See [decision 0090](../../docs/decisions/0090-receipt-retirement.md).
