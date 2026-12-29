# Two refund keys share one payment

A payment of 100 cents can fund A for 30 and B for 70. A retry for 30 or a conflicting request for 20 on A moves nothing. An initial B request for 71 exceeds the remaining funds. B can retry for 70 because rejection leaves the key unused.

Run from the repository root after `cargo build --locked --release --workspace`.

```sh
d=examples/ledger
p=./target/release/parallax
$p induct --spec "$d/spec.json" --model "$d/correct.json" --system "$d/system.json" --format json
$p trace --spec "$d/spec.json" --model "$d/correct.json" --system "$d/system.json" --history "$d/history.json" --format json
cargo test --locked -p parallax-engine --test ledger --test ledger_reference
```

Both commands exit 0. Check the ten proven results in the induction report. The [history](history.json) issues 30, 0, 0, 0, 70, 0 and 0 cents. Its seven steps provide concrete observations only.

## Why one successful credit per key follows

The [system](system.json) fixes a settled payment and admits every serial ordering of atomic requests. The event selector `key_b` is false for A and true for B. All amounts are unsigned 64-bit cents. The durable state satisfies three conditions.

- Remaining balance plus cumulative refunds equals the original payment.
- The sum of the two recorded amounts equals cumulative refunds.
- Each processed flag is true exactly when its amount is positive.

The [claims](spec.json) use widened sums to avoid overflow even when checking impossible input states. LED-01 fixes reset. LED-02 and LED-03 constrain totals and movement. LED-04 pays the first affordable positive request on an unused key and records it. LED-05 freezes all state on retries. LED-06 leaves an invalid first request without effect. LED-07 prevents interference by the other key. LED-08 requires defined outputs. IND-BASE and IND-STEP establish the three conditions at reset and after each transition of the [model](correct.json).

After a key succeeds, every further event either targets it and changes nothing or targets the other key and preserves its record. The sum of actual credits equals cumulative refunds by LED-03 and reset. The invariant bounds this sum by the payment. These arguments assume durable state, stable key identity and atomic execution. They exclude crashes, concurrent writers and external processors.

## Negative tests

[Seven mutations](../../crates/parallax-engine/tests/ledger.rs) edit named calculation bindings, leaving all requirements intact. Each has an independent reproduction from reset. Amounts below are cents on a payment of 100 unless specified.

| Fault | History | Observable failure |
| --- | --- | --- |
| Empty starting balance | Reset | LED-01 and IND-BASE fail |
| Accumulate repeated A credits | A30, A30 | LED-05 fails even though both induction checks hold |
| Always consult A's flag | A40, B60 | LED-04 fails when B receives zero |
| Clear B's flag on A | B40, A60 | LED-07 fails |
| Cap each key separately and clamp balance | A60, B60 | LED-02 fails with 120 refunded |
| Consume B on rejection | A60, B41 | LED-06 fails |
| Add one before subtracting it | B for the full maximum u64 payment | LED-08 fails and replay stops |

The [independent journal](../../crates/parallax-engine/tests/ledger_reference.rs) reconstructs balances from two optional successful amounts. It checks every three-event history over both keys and requests 0 through 3 for a two-cent payment, plus the worked example and 24 boundary histories.
