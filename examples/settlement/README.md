# A refund arrives before settlement

A 30-cent refund for B arrives before the payment settles. It moves nothing, and there is no queue. A notification for 99 cents conflicts with the expected 100. The next notification matches, so the balance becomes 100. Redelivering B's original request now pays 30. Repeating the settlement leaves 70 available.

Run from the root with the release binary built.

```sh
p=./target/release/parallax
d=examples/settlement
$p induct --spec "$d/spec.json" --model "$d/correct.json" --system "$d/system.json" --format json
$p trace --spec "$d/spec.json" --model "$d/correct.json" --system "$d/system.json" --history "$d/history.json" --format json
cargo test --locked -p parallax-engine --test settlement --test settlement_order
```

Both CLI commands exit 0. Expect 13 proven results. In the [history](history.json) only events 4 and 9 issue credits, 30 for B and 70 for A. A first attempt at 71 leaves A available. No later notification can replenish the balance.

## Event rules

The [model](correct.json) takes a fixed expected amount `paid` and three fields per event. For a settlement, `settlement` is true, `requested` is the notified amount and `key_b` is ignored. For a refund, `settlement` is false and `key_b` selects A when false or B when true. Every amount is a u64 number of cents. Assume serial atomic events authenticated for a single payment and durable state.

The [manifest](spec.json) requires empty reset (SET-01). Only a first matching positive notification funds the ledger (SET-02). All other notifications and early refunds leave state unchanged (SET-03 and SET-04). Once funded, [two-key rules](../ledger/README.md) apply to accepted, duplicate and rejected refunds, isolation and movement (SET-05 through SET-09). SET-10 and SET-11 enforce the cap, conservation and definedness. The [inductive invariant](system.json) equates balance plus refunds to zero before settlement and the expected payment afterward. Each flag corresponds to a positive recorded amount and the two amounts sum to total refunds.

Order matters. With 100 available, A60 then B50 pays only A. Reversing them pays only B. [Reference tests](../../crates/parallax-engine/tests/settlement_order.rs) reconstruct each delivery prefix, including all permutations of two matching notifications with different key bits, A60, A40 and B50. [Fault tests](../../crates/parallax-engine/tests/settlement.rs) reproduce replenishment after spending, funding on a mismatched notification and consuming an early request's key. No claim covers partial settlements, concurrent deliveries or external effects.
