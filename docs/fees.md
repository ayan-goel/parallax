# Merchant fee comparison

An enterprise merchant qualifies for a discount only above $1 million of prior monthly settlements. All inputs use whole USD cents. The current payment is excluded from volume. The [manifest](../examples/fees/spec.json) defines five required claims. It uses 29/1,000 and 1/40 as independent references for 290 and 250 basis points. Multiplication widens first because a valid payment times 290 can exceed the u64 range.

## Milestone 1 · Run the models

Run from the repository root after [building Diffstone](../README.md#try-the-fee-comparison). Each command is independent.

```sh
# Pass with five proofs. Capture the v1 evidence locally.
mkdir -p diffstone-out
diffstone verify --spec examples/fees/spec.json --model examples/fees/correct.json \
  --format json > diffstone-out/fees.json

# Exit 1. The discount wrongly starts at equality. FEE-01 fails.
diffstone verify --spec examples/fees/spec.json --model examples/fees/threshold.json

# Exit 2. An external service call has no modeled semantics.
diffstone verify --spec examples/fees/spec.json --model examples/fees/unsupported.json

# Exit 2. The solver has no query budget.
diffstone verify --spec examples/fees/spec.json --model examples/fees/correct.json --timeout-ms 0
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

[Golden inputs](../examples/fees/cases.json) include maximum integers. [Differential tests](../crates/diffstone-engine/src/eval/tests.rs) check these cases and 2,048 additional inputs using seed 20261229 against the reference arithmetic and [before](../examples/fees/before.rs) and [after](../examples/fees/after.rs) Rust functions. The [integration suite](../crates/diffstone-engine/tests/fees.rs) replays the solver's threshold violation against the [compiled regression](../examples/fees/threshold.rs). It also mutates the rate, membership check, rounding, multiplication width and baseline, and checks that an equivalent rewrite still passes.

## Milestone 3 · Planned source comparison

The Rust examples are compiled test oracles today. A future source frontend must translate both functions, prove preservation outside the change region and retain source identities, build flags and unsupported locations. Start with FEE-01. Replay counterexamples against both compiled functions before reporting a source refutation. Keep FEE-02 through FEE-05 visible as unrun until supported on source. A complete model report cannot fill those gaps.
