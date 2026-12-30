# Merchant fee comparison

An enterprise merchant qualifies for a discount only above $1 million of prior monthly settlements. All inputs use whole USD cents. The current payment is excluded from volume. The [manifest](../examples/fees/spec.json) defines five required claims. It uses 29/1,000 and 1/40 as independent references for 290 and 250 basis points. Multiplication widens first because a valid payment times 290 can exceed the u64 range.

## Milestone 1 · Run the models

Run from the repository root after [building Parallax](../README.md#try-the-fee-comparison). Each command is independent.

```sh
# Pass with five proofs. Capture the v1 evidence locally.
mkdir -p parallax-out
parallax verify --spec examples/fees/spec.json --model examples/fees/correct.json \
  --format json > parallax-out/fees.json

# Exit 1. The discount wrongly starts at equality. FEE-01 fails.
parallax verify --spec examples/fees/spec.json --model examples/fees/threshold.json

# Exit 2. An external service call has no modeled semantics.
parallax verify --spec examples/fees/spec.json --model examples/fees/unsupported.json

# Exit 2. The solver has no query budget.
parallax verify --spec examples/fees/spec.json --model examples/fees/correct.json --timeout-ms 0
```

The [threshold variant](../examples/fees/threshold.json) changes one strict comparison. Z3 can select a payment of 35 cents at the threshold, yielding 1 cent before and 0 after. Other amounts can also expose the bug. Copy the replay command from the text result or pass the JSON witness's `inputs` object to `evaluate --inputs` with the same files.

## Golden cases

| Enterprise | Prior volume | Amount | Before | After | Why |
| --- | ---: | ---: | ---: | ---: | --- |
| Yes | 100,000,000 | 10,000 | 290 | 290 | Exact threshold |
| Yes | 100,000,001 | 10,000 | 290 | 250 | First eligible cent |
| No | 100,000,001 | 10,000 | 290 | 290 | Membership matters |
| Yes | 100,000,001 | 39 | 1 | 0 | Floor division |
| Yes | 100,000,001 | 40 | 1 | 1 | Rounding can preserve the fee |
| Yes | 100,000,001 | 0 | 0 | 0 | Zero |

[Golden inputs](../examples/fees/cases.json) include maximum integers. [Differential tests](../crates/parallax-engine/src/eval/tests.rs) check these cases and 2,048 additional inputs using seed 20261229 against the reference arithmetic and [before](../examples/fees/before.rs) and [after](../examples/fees/after.rs) Rust functions. The [integration suite](../crates/parallax-engine/tests/fees.rs) replays the solver's threshold violation against the [compiled regression](../examples/fees/threshold.rs). It also mutates the rate, membership check, rounding, multiplication width and baseline, and checks that an equivalent rewrite still passes.

## Milestone 3 · Restricted Rust comparison

Run each command independently with `rustc`, its native linker and Z3 on PATH. See [the accepted grammar](decisions/0015-restricted-rust.md) and [conditional returns](decisions/0024-branch-returns.md).

```sh
parallax compare --spec examples/fees/spec.json --base examples/fees/before.rs --candidate examples/fees/after.rs
parallax compare --spec examples/fees/spec.json --base examples/fees/before.rs --candidate examples/fees/equivalent.rs
parallax compare --spec examples/fees/spec.json --base examples/fees/before.rs --candidate examples/fees/threshold.rs
parallax compare --spec examples/fees/spec.json --base examples/fees/before.rs --candidate examples/fees/unsupported.rs

parallax replay --spec examples/fees/spec.json --base examples/fees/before.rs --candidate examples/fees/threshold.rs \
  --inputs '{"amount":"10000","enterprise":"true","monthly_volume":"100000000"}'
```

The first two pass, the threshold fails FEE-01, and the unsupported calculation exits 2. Replay reports 290 and 250 cents. Its successful execution is a single observation.

Use [Rust advice](rust-advice.md) to check a proposed change to the threshold without modifying the candidate.

The [nested implementation](../examples/fees/branches.rs) returns zero below 40 cents in the discounted branch. At 40 cents the fee becomes one cent. All five claims pass and the compiler confirms all five replay inputs.

```sh
parallax compare --spec examples/fees/spec.json --base examples/fees/before.rs --candidate examples/fees/branches.rs
```

The scheduler example uses a different domain. It doubles capacity for priority requests while preserving eight slots for all others. Replace `after.rs` with `regression.rs` for the unauthorized nine-slot result.

```sh
parallax compare --spec examples/capacity/spec.json --base examples/capacity/before.rs --candidate examples/capacity/after.rs
```

## An exclusion guard

The [exclusion version](../examples/fees/exclusions.rs) charges the standard rate if either the account lacks enterprise status or prior volume is at most 100,000,000 cents. It reverses the order of the two rate choices. The underlying requirements stay fixed.

Run in Bash from the repository root with the release binary on PATH.

```bash
set -eu
d=examples/fees
work=$(mktemp -d)
pair=(--spec "$d/spec.json" --base "$d/before.rs" --candidate "$d/exclusions.rs")
parallax inspect-rust --spec "$d/spec.json" --source "$d/exclusions.rs" --spans
parallax compare "${pair[@]}" --format json > "$work/exclusions.json"
parallax replay-evidence "${pair[@]}" --report "$work/exclusions.json"
```

The comparison passes all five requirements. Inspection shows that the volume check runs when `!enterprise` is false. Changing only `<=` to `<` would discount an enterprise payment at exactly the threshold. [The regression test](../crates/parallax-rust/tests/guard_replay.rs) requires FEE-01 to fail on that edit and the compiled functions to reproduce the counterexample.

## Three conditions in one guard

The [chained fee example](../examples/fees/chained.rs) returns zero when the customer qualifies and the payment is below 40 cents. At exactly 40 cents, a 250 basis point fee is one cent. Changing only `amount < 40` to `amount <= 40` breaks FEE-02 on that payment.

Run in Bash from the repository root with the release binary, Z3, Rust, a native linker and jq on PATH.

```bash
set -eu
d=examples/fees
work=$(mktemp -d)
pair=(--spec "$d/spec.json" --base "$d/before.rs")
parallax compare "${pair[@]}" --candidate "$d/chained.rs"
sed 's/amount < 40/amount <= 40/' "$d/chained.rs" > "$work/boundary.rs"
parallax compare "${pair[@]}" --candidate "$work/boundary.rs" --format json > "$work/proof.json" || test "$?" = 1
jq '.replays[] | select(.purpose == "violation") | {id, inputs, observed}' "$work/proof.json"
parallax replay-evidence "${pair[@]}" --candidate "$work/boundary.rs" --report "$work/proof.json"
```

Expect five proofs on the original, one compiled violation with outputs 1 and 0 on the edit, and a successful audit of the saved failure. [Decision 0067](decisions/0067-chained-guards.md) defines the four-term limit. Combining `&&` and `||` in the same guard remains unsupported.
