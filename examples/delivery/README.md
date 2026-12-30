# An acknowledgement arrives before a duplicate refund

One 100-cent payment has a single stable refund key. A client requests 60 cents, then retries with 90 cents. A worker must send the 60 cents it already persisted. After a crash, a delayed reply can confirm the first payment even while a duplicate is still in transit. Can the provider pay again after local completion?

## Reproduce the result

Run these commands from the repository root with Z3 on PATH and a release build.

```sh
set -eu
p=./target/release/parallax
d=examples/delivery
for model in correct redirect wrong_ack duplicate; do
  set -- --spec "$d/spec.json" --system "$d/system.json" --model "$d/$model.json"
  status=0
  "$p" induct "$@" || status=$?
  if [ "$model" = correct ]; then test "$status" = 0; else test "$status" = 1; fi
  "$p" search "$@" --alphabet "$d/alphabet.json" --depth 5
  "$p" trace "$@" --history "$d/history.json"
done
cargo test --locked -p parallax-engine --test delivery
```

The [correct model](correct.json) proves all nine [business claims](spec.json) and both [induction obligations](system.json). It exhausts all 1,365 histories over the four supplied choices through length five, counting reset. The [alphabet](alphabet.json) exercises persistence, dispatch, delivery and a mismatched reply. The separate [17-event history](history.json) exercises local crashes, completion, conflicting requests and genuine replies.

| Fault | Refuted obligations | Shortest failure from reset within this alphabet |
| --- | --- | --- |
| [Trust the retry payload](redirect.json) | DLV-03, IND-STEP | Event 2 dispatches 90 instead of 60. |
| [Accept a mismatched reply](wrong_ack.json) | DLV-06 | Event 4 accepts a reply for 90 on a 60-cent receipt. |
| [Pay every delivery](duplicate.json) | DLV-05 | Event 5 pays the same key again after retransmission. |

In the longer history both the correct and duplicate models issue 60 at event 6. An acknowledgement at event 9 disappears in a crash at event 10. The worker retransmits at event 12. A matching acknowledgement then arrives before the new delivery and the worker durably completes at event 14. The duplicate model pays another 60 at event 15. Its receipt remains 60, so the invariant still holds. DLV-05 checks the actual emitted credit. A successful trace or search is diagnostic and grants no release authority.

## Event contract

Use decimal strings for `paid`, `action` and `payload`. The payment is fixed, settled and denominated in whole cents. Each action is one atomic event. Unused payloads may have any u64 value.

| Action | Operation | Effect |
| --- | --- | --- |
| 0 | Persist | Accept the first positive payload up to the payment. Ignore every later request. |
| 1 | Dispatch | Queue the durable amount if unfinished. Repeated identical messages share one transport slot. |
| 2 | Deliver | Consume a queued message. Atomically pay and store a receipt only on first use of the key. |
| 3 | Receive reply | Set the volatile acknowledgement only for a matching positive receipt while unfinished. |
| 4 | Complete | With a prior acknowledgement, persist completion and clear the acknowledgement. |
| 5 | Crash | Lose the acknowledgement. Preserve the message, intent, receipt and completion. |
| 6 or larger | Ignore | Preserve all state and pay nothing. |

The sender cannot change the operation key or inject an independent transfer. The provider receipt is durable. The transport can delay a reply indefinitely. The [decision record](../../docs/decisions/0049-delivery.md) describes the assumptions, including the single message slot, and why separate event checks matter.
