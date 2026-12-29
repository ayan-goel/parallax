# Milestone 3 · Merchant fee comparison

**Planned source-level comparison.** The compiled Rust fixtures and `compare` command are future work. The [five obligations](../SPEC.md#reference-case) define acceptance.

A merchant pays 2.9% on each transaction. Enterprise merchants above $1 million in previously settled monthly volume get a new rate of 2.5%. The current transaction does not contribute to eligibility. All values are USD cents. The threshold is strict.

A candidate fixture could look like this.

```rust
pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
    let bps: u128 = if enterprise && monthly_volume > 100_000_000 {
        250
    } else {
        290
    };
    ((amount as u128 * bps) / 10_000) as u64
}
```

Use a separately authored reference for the rules. Observe returned cents and any execution failure. Widening before multiplying is essential because a valid `u64` amount multiplied by 290 can exceed `u64::MAX`. The widened product fits within 128 bits and the fee cannot exceed the amount. Check the conversions and panic behavior explicitly.

## Golden cases

| Enterprise | Prior volume | Amount | Before | After | Why |
| --- | ---: | ---: | ---: | ---: | --- |
| Yes | 100,000,000 | 10,000 | 290 | 290 | Exact threshold |
| Yes | 100,000,001 | 10,000 | 290 | 250 | First eligible cent |
| No | 100,000,001 | 10,000 | 290 | 290 | Membership matters |
| Yes | 100,000,001 | 39 | 1 | 0 | Floor division |
| Yes | 100,000,001 | 40 | 1 | 1 | Rounding can preserve the fee |
| Yes | 100,000,001 | 0 | 0 | 0 | Zero |

Exercise below-threshold volume, maximum integers, wrong rate, missing membership, nearest-cent rounding, multiplication before widening, a broken baseline and an equivalent refactor. Compare translated and compiled observations on boundaries and seeded random inputs. Report the seed. These samples test translation fidelity.

## First vertical slice

Start with FEE-01. Under the valid input domain, assert that the customer is outside the allowed region and the outputs differ. Check branch feasibility and run the negated preservation query on the real translated sources. For a `>=` regression the first row is a witness with a 40-cent difference. Accept any input that replays the specified violation on both compiled functions. Preserve an unconfirmed model as unknown.

```bash
# Proposed interface only
vergil compare --base examples/fees/before.rs \
  --candidate examples/fees/after.rs \
  --spec examples/fees/approved.yaml --format json
```

Include source identities, goal revisions, assumptions, tool versions, exact solver input, results and replay commands. For the full manifest, FEE-02 through FEE-05 remain explicitly unrun until implemented. A proof of FEE-01 alone leaves that comparison incomplete. Include unsupported and timeout cases before calling the demo complete.
