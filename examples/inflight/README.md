# Two in-flight refunds with equal amounts

Two distinct keys A and B can each reserve 50 cents on one 100-cent payment. A reply for A arrives at the worker handling B. Matching amounts alone cannot establish which refund finished.

## Protocol

A fixed payment in whole u64 cents is already settled. Each key has one durable reservation amount, one transport slot, a durable provider receipt, a volatile acknowledgement and a durable completion bit. Zero means unreserved. Reset both amounts to zero and clear every flag. Use a serial order of atomic events, each with four fields. `key_b` selects B when true and A otherwise. `reply_b` independently identifies the authenticated key of an incoming reply. Ignore irrelevant fields.

| Action | Effect |
| --- | --- |
| 0 | Reserve and queue a first positive `amount` if both commitments fit, or queue a matching retry of an unfinished reservation. Coalesce identical messages in the same slot. |
| 1 | Deliver only the selected queued message. Empty its slot. On first delivery, atomically record a receipt and issue the reserved amount for that key. Never pay a repeat. |
| 2 | Accept an acknowledgement only if its authenticated key matches the selected worker, that key has a receipt, `amount` matches its reservation and it is unfinished. Invalid replies cannot clear an earlier acknowledgement. |
| 3 | Complete the selected key only after acknowledgement, clearing that acknowledgement. Leave queued retries intact. |
| 4 | Crash locally. Lose both acknowledgements and preserve all durable records and queued messages. |
| Other | Preserve all state and pay nothing. |

No event can change an accepted amount or spend a completed reservation again. Every event other than a crash leaves the other key untouched and credits it zero. Rejection never consumes a key. Once issued, a receipt remains present even after completion. A slot may still hold a duplicate when the worker finishes. This model assumes stable key routing, authentic reply identity and atomic provider deduplication per key. It covers neither liveness, unbounded queues, network authentication nor the atomicity of a real payment provider.

## Reproduce the wrong-key acknowledgement

Run in Bash from the repository root with the release binary, jq and Z3 on PATH. Keep both keys at 50 cents. The mutation deliberately trusts the amount without checking which key the reply names.

```bash
set -eu
d=examples/inflight
work=$(mktemp -d)
inputs=(--spec "$d/spec.json" --system "$d/system.json" --format json)
parallax induct "${inputs[@]}" --model "$d/correct.json" > "$work/proof.json"
parallax replay-evidence "${inputs[@]}" --model "$d/correct.json" --report "$work/proof.json"
jq '(.bindings[] | select(.name=="reply_matches") | .value) = {bool:true}' \
  "$d/correct.json" > "$work/wrong.json"
parallax induct "${inputs[@]}" --model "$work/wrong.json" > "$work/failure.json" || test "$?" = 1
jq -e '[.report.results[] | select(.outcome=="refuted") | .id] == ["FLT-05","FLT-10"]' "$work/failure.json"
for model in "$d/correct.json" "$work/wrong.json"; do
  parallax trace "${inputs[@]}" --model "$model" --history "$d/history.json" \
    | jq '[.steps[4:6][] | {violated, ack: .evaluation.outputs.next_ack_b, done: .evaluation.outputs.next_done_b}]'
done
```

Expect 13 business proofs and two induction proofs on the correct model. The [audit](../../docs/state-replay.md) repeats 30 queries. At event 5 a reply for A reaches B. The correct worker ignores it. The faulty worker sets B's acknowledgement and completes B at event 6. The invariant still holds. Only the per-event rules expose the error.

## Other failures from reset

The [regression tests](../../crates/parallax-engine/tests/inflight.rs) change one binding at a time. The table distinguishes all refuted obligations over the model domain from the first concrete failure in the [15-event history](history.json).

| Mutation | Refuted obligations | First observable failure |
| --- | --- | --- |
| Ignore reply key | FLT-05, FLT-10 | Event 5 accepts an acknowledgement for the wrong key on B. |
| Consume B on any delivery | FLT-08, FLT-09 | Event 3 clears both slots and issues both credits in response to A alone. |
| Pay A on every delivery | FLT-04 | Event 13 pays A again after completion at event 12. |
| Check B against the entire payment | FLT-07, FLT-08, FLT-12, IND-STEP | Change the second request to 51 cents. Event 2 promises 101 cents against 100. |

In the correct run, the two 50-cent credits occur at events 3 and 4. The crash at event 10 clears both acknowledgements. A fresh matching reply permits A to complete before its delayed duplicate arrives. Neither that delivery nor a later completion pays again. Trace success is diagnostic only. [Decision 0064](../../docs/decisions/0064-inflight.md) documents assumptions and review.
