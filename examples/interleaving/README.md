# Two readers and a stale refund decision

Two workers read the same 100-cent payment before either commits. Worker 0 asks for 60 cents on key A. Worker 1 either asks for 50 on key B or retries key A with 30. Both requests are individually affordable. A read never reserves funds.

| History | Rechecked total | Stale total | First failing event in the stale model |
| --- | ---: | ---: | --- |
| [Different keys](competing.json) | 60 | 110 | Event 4 pays 50 with only 40 available. INT-06 and INT-07 fail. |
| [Conflicting retry](conflict.json) | 60 | 90 | Event 4 pays another 30 on A and overwrites its 60-cent record. INT-06 fails even though 90 fits the cap. |

Both histories start from reset. Both stale transitions break the invariant on event 4. The [stale model](stale.json) changes just the `recheck` binding to true. The [correct model](correct.json) checks the current key and remaining capacity in the same atomic event that pays and records a successful refund.

## Replay

Run from the repository root with Z3 on PATH after building the release binary.

```sh
p=./target/release/parallax
d=examples/interleaving
$p induct --spec "$d/spec.json" --model "$d/correct.json" --system "$d/system.json"
$p induct --spec "$d/spec.json" --model "$d/stale.json" --system "$d/system.json" || test "$?" = 1
for case in competing conflict; do
  $p trace --spec "$d/spec.json" --model "$d/stale.json" --system "$d/system.json" --history "$d/$case.json"
  $p search --spec "$d/spec.json" --model "$d/stale.json" --system "$d/system.json" --alphabet "$d/$case.json" --depth 4
done
cargo test --locked -p parallax-engine --test interleaving
```

Expect exit 0 for induction on the rechecked model and exit 1 for stale induction, which refutes INT-06, INT-07 and IND-STEP. Completed traces and successful searches exit 0 even when showing a failure. Each supplied history doubles as a four-choice alphabet. Search includes reset and explores words with replacement in length order. It finds a four-event witness on attempt 113 of 341 planned for each stale case. The correct model exhausts both searches. Minimality applies only to these alphabets.

## What a step means

Supply all four event fields as strings. `worker_1` selects worker 1 when true and worker 0 otherwise. A read (`commit=false`) stores `requested` and `key_b` only in an idle slot and only for a currently affordable, positive request on an unused key. A commit (`commit=true`) consumes that worker's slot even after a failed recheck. The commit ignores its own amount and key fields. Later attempts require new reads.

The [requirements](spec.json) cover reset, staging, slot consumption, worker isolation, successful and rejected commits, the cumulative cap and defined arithmetic. The [invariant](system.json) ties total refunds to both committed key amounts and bounds each pending request independently. Overlapping requests can sum to more than the payment before commit.

The [tests](../../crates/parallax-engine/tests/interleaving.rs) compare 480 histories with a serial ledger in commit order. For each of four key pairs they exercise all six orders preserving each worker's read before its commit. The 20 amount cases include every pair from 0 through 3 cents on a two-cent payment, conflicting 60 and 30 cent attempts on 100 cents, zero funds, and two maximum-width boundaries. A separate trace checks busy reads, empty commits and corrected redelivery.

[Decision 0037](../../docs/decisions/0037-interleaving.md) states the atomicity assumptions. No guarantee follows for an implementation that separates the recheck from the write, issues external payments independently or requires progress under arbitrary scheduling.
