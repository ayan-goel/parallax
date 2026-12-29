# One payment, one refund key

One key may issue at most one credit. A valid request names a positive amount no larger than the original payment. A rejected first request leaves the key available. After the first successful request, every retry leaves the key, balances and cumulative refund unchanged, including a retry with a different amount.

Run from the repository root with Z3 on PATH. The second verification intentionally exits 1.

```sh
cargo build --locked --release
./target/release/parallax verify --spec examples/refunds/spec.json --model examples/refunds/correct.json
./target/release/parallax verify --spec examples/refunds/spec.json --model examples/refunds/double.json
cargo test --locked -p parallax-engine --test refunds
```

## Check the invariant and replay a history

```sh
d=examples/refunds
./target/release/parallax induct --spec "$d/spec.json" --model "$d/correct.json" --system "$d/system.json"
./target/release/parallax trace --spec "$d/spec.json" --model "$d/double.json" --system "$d/system.json" --history "$d/history.json"
```

The [system](system.json) gives the verifier one invariant to substitute at reset and after a step. With `induct` the seven business claims and two generated obligations are all proven on the correct calculation. With the faulty one, the same invariant still holds, yet REF-05 fails. The [history](history.json) demonstrates the reachable duplicate. See [the induction contract](../../docs/decisions/0017-induction.md) for the scope.

## State and assumptions

The [manifest](spec.json) uses [typed model v1](../../docs/model-format.md). Each transition sees a fixed `paid` amount, the previous state `(balance, refunded, processed)` and a new event `requested`. Amounts are unsigned 64-bit cents. Outputs include the reset state, successor state and `credit`, the **new** money movement in this step. A caller might separately return a cached response for a duplicate. Response contents are outside this model.

Use reset once. Feed each successor back as the next input state. Requests occur in a total order, one atomic transition at a time. The key never expires, the state persists and the initial payment never changes. There is no second key, concurrent access, crash recovery, reordering within a step, reversal, external payment processor or separate ledger write. The model cannot establish that a service enforces those assumptions or guarantees delivery.

## Why the one-step checks suffice

Let `P` mean `balance + refunded = paid` and `processed` is true exactly when `refunded > 0`. Reference sums use 128-bit arithmetic so the guard is defined even on impossible states. The implementation uses checked 64-bit arithmetic.

| Claim | Obligation |
| --- | --- |
| REF-01 | For every payment, reset yields `(paid, 0, false)` regardless of the other inputs. This implies P. |
| REF-02 | From any state satisfying P, every request yields a successor satisfying P. |
| REF-03 | Balance falls by exactly the new credit and refunded cents increase by that amount. |
| REF-04 | With an unused key, the first valid request credits its exact amount and sets the flag. |
| REF-05 | A consumed key issues zero credit and preserves all state. |
| REF-06 | A zero or excessive amount with an unused key issues zero credit and preserves all state. |
| REF-07 | All observed step results are defined under P, including both checked arithmetic operations. |

[The correct calculation](correct.json) satisfies all seven obligations. REF-01 and REF-02 give the base case and inductive step. From P, an unused key implies zero previous refunds and a balance equal to the payment. REF-04 and REF-06 exhaust this case. After a success, REF-05 applies forever because it preserves the flag and REF-02 preserves P. Consequently there can be at most one positive credit in any finite sequence under the assumptions. Summing REF-03 over such a sequence gives total credits equal to the final refunded amount.

Z3 checks the base and transition formulas individually. The induction argument above connects them. Parallax does not infer this invariant or construct a general temporal proof certificate.

## A reachable double credit

[The faulty calculation](double.json) treats a matching amount as permission to reuse a consumed key. All conservation checks still hold. Only REF-05 fails.

| Event for a 100-cent payment | New credit | Next balance | Total refunded | Processed |
| --- | ---: | ---: | ---: | --- |
| Initial state | 0 | 100 | 0 | false |
| Request 30 | 30 | 70 | 30 | true |
| Repeat 30 in the faulty calculation | 30 | 40 | 60 | true |
| Repeat 30 in the correct calculation instead | 0 | 70 | 30 | true |

Replay the two steps of the faulty calculation. The second input uses the first successor.

```sh
./target/release/parallax evaluate --spec examples/refunds/spec.json --model examples/refunds/double.json \
  --inputs '{"paid":"100","balance":"100","refunded":"0","processed":"false","requested":"30"}'
./target/release/parallax evaluate --spec examples/refunds/spec.json --model examples/refunds/double.json \
  --inputs '{"paid":"100","balance":"70","refunded":"30","processed":"true","requested":"30"}'
```

The [regression suite](../../crates/parallax-engine/tests/refunds.rs) also reconstructs the solver's own witness from reset using two identical requests. It compares histories of three events over boundary amounts against a separate first-valid-request calculation, including zero, partial refunds, full refunds, conflicting retries and maximum integers. These finite tests validate concrete behavior separately from the inductive argument.
