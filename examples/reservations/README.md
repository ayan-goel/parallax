# Two refunds in flight

An expected payment of 100 cents settles. A reserves 60. B first asks for 50 and then 40. The first request would promise more money than the payment covers even though neither refund has been issued. Both accepted reservations survive a crash. After both sends, another crash loses both acknowledgements. Redelivery must restore the acknowledgements without moving another cent.

From the repository root, run the release binary with Z3 on PATH.

```sh
p=./target/release/parallax
d=examples/reservations
$p induct --spec "$d/spec.json" --system "$d/system.json" --model "$d/correct.json" --format json
$p trace --spec "$d/spec.json" --system "$d/system.json" --model "$d/correct.json" --history "$d/history.json" --format json
cargo test --locked -p parallax-engine --test reservations --test reservation_reference
```

Expect exit 0 on both commands. The first checks all 12 [requirements](spec.json) plus initialization and preservation of the [invariant](system.json). The second replays a [19-event history](history.json) from reset. Only events 10 and 11 emit credits of 60 and 40 cents. Trace completion alone carries no release authority.

## Event protocol

One authenticated payment has a fixed expected amount `paid` in u64 cents. Start unsettled with two free keys and zero money issued. Each delivery is an atomic step. Supply all three fields `action`, `key_b` and `requested` on every event, even for ignored fields. Use decimal and Boolean strings. False selects A and true selects B.

| Action | Effect |
| --- | --- |
| 0 · Settle | The first positive notification matching `paid` enables reservations. Ignore the key. |
| 1 · Reserve | A free key accepts a positive amount if both commitments plus this request fit within settled funds. Keep the accepted amount even after completion. |
| 2 · Send | For reserved, incomplete work, use the recorded amount. A first dispatch records a durable receipt and pays. Repeats recover the acknowledgement without paying again. |
| 3 · Complete | If acknowledged, mark the key complete and clear its acknowledgement. |
| 4 · Crash | Clear both acknowledgements. Preserve all durable fields. |

Only actions 0 and 1 read `requested`. Ignored or disabled events preserve every field, even volatile acknowledgements, and emit zero. A conflicting reservation cannot replace an accepted amount. A rejected request may be redelivered. No queue, cancellation or release of committed funds is modeled.

## What the checks cover

RSV-01 fixes reset. RSV-02 through RSV-08 partition admitted events into settlement, reservation, first send, repeat send, completion, crash and no change. RSV-09 isolates the other key and protects settlement. RSV-10 ties cumulative refunds to the emitted credit. RSV-11 checks the cap on promised and paid funds. RSV-12 requires every step output to be defined.

The [fault tests](../../crates/parallax-engine/tests/reservations.rs) change one binding of the [model](correct.json) at a time. Each test requires both a solver witness and a failure in the same worked history.

| Fault | First failure from reset | Observable consequence |
| --- | --- | --- |
| Count only issued refunds at reservation time | Event 6, RSV-08 and RSV-11 | B reserves 50 while A holds 60. Dispatches eventually pay 110. |
| Drop an unissued A reservation on crash | Event 9, RSV-07 | A loses 60. Only B receives 40. The cap and both induction obligations still hold. |
| Check a volatile acknowledgement for deduplication | Event 13, RSV-05 and RSV-11 | A is paid twice. Cumulative payments reach 160 on this event. |

Once a state violates the invariant, later payments are raw trace observations outside the business guards. The first failing event in each row starts inside the admitted domain.

An [independent ledger interpreter](../../crates/parallax-engine/tests/reservation_reference.rs) checks the worked example, 18 boundary histories, 120 orderings of a notice and competing requests, and 720 orderings of dispatch, completion, crash and retry. These finite tests complement the full-width model proofs.

[Decision 0031](../../docs/decisions/0031-reservations.md) describes the durability and provider assumptions. Overlapping reservations use a serial event order. Concurrent writes, source code, actual provider behavior and eventual delivery remain outside this example.
