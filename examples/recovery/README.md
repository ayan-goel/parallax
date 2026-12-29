# A crash after payment

The provider credits 40 cents. The worker crashes before it records completion. What happens when it retries the same key?

Run both providers against the same [requirements](spec.json), [system](system.json) and [history](history.json) from the repository root.

```sh
d=examples/recovery
p=./target/release/parallax
for m in correct unsafe; do
  "$p" induct --spec "$d/spec.json" --system "$d/system.json" --model "$d/$m.json" --format json
  "$p" trace --spec "$d/spec.json" --system "$d/system.json" --model "$d/$m.json" --history "$d/history.json" --format json
done
cargo test --locked -p parallax-engine --test recovery --test recovery_order
```

| Action | Local observation | [Deduplicating](correct.json) credit | [Unsafe](unsafe.json) credit |
| --- | --- | ---: | ---: |
| 0 | Persist intent | 0 | 0 |
| 1 | Send and receive acknowledgement | 40 | 40 |
| 3 | Lose volatile acknowledgement | 0 | 0 |
| 1 | Recover by resending | 0 | 40 |
| 2 | Record completion | 0 | 0 |

The correct model proves all ten obligations and exits 0. The unsafe model refutes REC-04 and exits 1. Both finite traces complete with exit 0. Inspect the credits and violations. The durable state alone cannot distinguish the two totals.

## Contract

One stable key names one fixed u64 amount in cents. Zero cannot create intent. Local intent and completion survive every crash. The provider records a durable receipt atomically with payment. Acknowledgement is volatile. Events are serial and each event is atomic. Recovery uses an explicit resend. There is no background work.

REC-01 fixes reset. REC-02 records intent. REC-03 requires the first authorized send to pay exactly the intended amount. REC-04 prevents later sends from paying again while allowing acknowledgement recovery. REC-05 requires acknowledgement to record completion. REC-06 clears only volatile state on a crash. REC-07 covers inapplicable and unknown events. REC-08 requires defined outputs.

Completion implies a provider receipt, a receipt implies durable intent, and intent requires a positive amount. An acknowledgement implies a receipt without completion. IND-BASE and IND-STEP establish these implications. The receipt persists, so the first-send rule can pay at most once. This argument depends on the provider enforcing REC-04. It guarantees neither delivery nor eventual completion. [Fault tests](../../crates/parallax-engine/tests/recovery.rs) additionally erase an intent and allow completion before payment. [History tests](../../crates/parallax-engine/tests/recovery_order.rs) exercise interruptions and retries.

## Find a shorter failure

The unsafe provider also pays twice without a crash. Search over [the four actions](alphabet.json) at a fixed amount of 40.

```sh
d=examples/recovery
./target/release/parallax search --spec "$d/spec.json" --system "$d/system.json" --model "$d/unsafe.json" --alphabet "$d/alphabet.json" --depth 3 --format json
```

History 27 of 85 is the first failure. Persist once and send twice (0, 1, 1). Save the JSON `history` object as the input to `trace` to replay REC-04. Depth two exhausts all 21 histories without exposing the fault. The safe provider exhausts all 85 histories at depth three. Neither bounded result can replace induction. See [search limits](../../docs/decisions/0022-bounded-search.md).
