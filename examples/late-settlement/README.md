# The refund that settles after a timeout

A customer is owed one 40-cent refund. Its first transfer times out. A worker can request a second transfer under a different attempt ID. What stops both attempts from settling?

## Contract

One authorized, fixed amount in u64 cents belongs to one refund. The first attempt and the retry each have their own stable transfer ID. The provider finalizes each ID at most once. It does not deduplicate the two IDs against one another. Events are serialized and durable. Each delivery is one atomic transition. The worker may see many timeouts before the first transfer's final outcome, or never receive one. A final decline is authoritative and irreversible. A later conflicting notification cannot move money. There is no third attempt.

The `primary` and `retry` state fields use the same status codes. Zero is unused, 1 pending, 2 settled and 3 finally declined. A separate `timed_out` flag remembers whether any timeout was observed while the primary was pending. It stays true even after a terminal result. Start with both attempts unused and the flag false. Each action is an unsigned integer.

| Action | Effect |
| --- | --- |
| 0 | Submit the primary exactly once for a positive amount. |
| 1 | Record a timeout of a pending primary. Neither transfer changes status. |
| 2 | Settle only a pending primary, emitting one credit of the authorized amount. |
| 3 | Finally decline only a pending primary, paying nothing. |
| 4 | Submit a previously unused retry only after final primary decline, paying nothing yet. |
| 5 | Settle only a pending retry, emitting one credit of the authorized amount. |
| 6 | Finally decline only a pending retry, paying nothing. |
| Other | No effect. |

Disabled events preserve every field and pay nothing. Each accepted transition preserves fields outside its named effect. Only the two settlement events can emit credit. No timeout makes a transfer eligible for resubmission. Under these assumptions the worker may have to wait indefinitely. This safety model makes no guarantee of progress, correct provider finality or recovery across non-atomic local writes.

## When to retry

The [late history](late.json) submits the primary, observes a timeout, requests a retry, then delivers retry settlement before the late primary settlement. The [decline history](declined.json) adds an irreversible decline and a second retry request. Conflicting and repeated notifications follow. The amount is 40 cents throughout.

| Policy | Late primary | Final decline | Refuted obligations |
| --- | ---: | ---: | --- |
| [Require final decline](final.json) | 40 cents | 40 cents | None |
| [Allow retry on timeout](early.json) | 80 cents | 40 cents | LATE-09, LATE-10, IND-STEP |
| [Block retry after any timeout](stalled.json) | 40 cents | 0 cents | LATE-06 |

The early model first fails on event 3. It opens a second transfer while the first is still pending. Neither has paid at that point. The later credits are concrete observations outside the invariant. The stalled model first fails at event 5 of the decline history. Its timeout flag hides the later definitive rejection. Both induction checks can hold even though it fails the required submission rule.

## Reproduce the results

Run in Bash from the repository root with the release binary, Z3 and jq on PATH.

```bash
set -eu
work=$(mktemp -d)
d=examples/late-settlement
for m in final early stalled; do
  args=(--spec "$d/spec.json" --model "$d/$m.json" --system "$d/system.json" --format json)
  status=0
  parallax induct "${args[@]}" > "$work/$m.json" || status=$?
  if [ "$m" = final ]; then test "$status" = 0; else test "$status" = 1; fi
  echo "$m"
  jq '[.report.results[] | select(.outcome != "proven") | .id]' "$work/$m.json"
  parallax replay-evidence "${args[@]}" --report "$work/$m.json" |
    jq '{saved_decision, queries: .model_audit.queries_replayed}'
  for history in late declined; do
    parallax trace "${args[@]}" --history "$d/$history.json" --reduce |
      jq '{failure_event, kept_events, total: ([.original.steps[].evaluation.outputs.credit | tonumber] | add)}'
  done
done
for m in final early; do
  parallax search --spec "$d/spec.json" --system "$d/system.json" --model "$d/$m.json" \
    --alphabet "$d/alphabet.json" --depth 5 --format json |
    jq '{status, histories_checked, history}'
done
```

Each audit repeats 26 queries. The [alphabet](alphabet.json) deliberately excludes declines to isolate late payment. The safe search exhausts 3,906 histories. The early search finds the three-event prefix 0, 1, 4. The [reduced history](../../docs/trace-reduction.md) omits later transfers. Use the complete original to sum credits. See [decision 0079](../../docs/decisions/0079-late-settlement.md).
