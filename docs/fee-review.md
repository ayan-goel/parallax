# Review the merchant discount from policy to fix

An enterprise customer should pay the discounted rate only **above** $1 million in prior monthly settlements. Two edits can hide one another. The proposed implementation discounts a payment at exactly $1 million. The proposed policy stops checking preservation at exactly that boundary.

Run from the repository root with Git, Python 3.9 or later, Rust 1.88, a native linker and Z3. After the build the walkthrough is local. It uses a synthetic recording and needs no AI login, API key, external account or network access.

```bash
cargo build --locked --release --workspace
python3 -B tools/demo_fee_review.py
```

The [driver](../tools/demo_fee_review.py) uses different committed fixture paths at the same pinned HEAD. It leaves the checkout unchanged. The labels describe the order of the examples, not Git ancestry. Each command must return its expected result, including the two deliberate failures. The driver exits 0 only when every step agrees.

| Step | Expected result | What to inspect |
| --- | --- | --- |
| 1. Review the proposed policy | Review required, exit 2 | [Lost coverage](revisions.md#review-committed-requirements-separately) for FEE-01 at 100,000,000 cents. |
| 2. Verify the candidate under the approved policy | Fail, exit 1 | A [compiled violation](git-audit.md) at equality and four independent proofs. The [path](expression-spans.md#inspect-one-assignment) shows the inclusive comparison evaluated true. |
| 3. Check the recorded edit | All five claims proven | The suggestion changes `>=` to `>`. [Replaying the suggestion](rust-advice.md#audit-a-saved-suggestion) checks both source reports and the original compiled violation. |
| 4. Verify the actual corrected file | Pass, exit 0 | An independent Git comparison and CI audit. [History](history.md#replay-a-restricted-rust-comparison) identifies FEE-01 as resolved under unchanged requirements and baseline. |

The solver chooses a payment that exposes the mistake. At 35 cents, the original fee is 1 cent and the faulty fee is 0 cents. At $100 the difference is 40 cents. The policy review's symbolic assignment can have a different amount because it only needs to show a lost part of the input domain.

## Keep the evidence

Without `--out`, reports are temporary. To keep them use a new directory under a trusted parent. Existing destinations are refused. In Bash with jq, run the following from the repository root.

```bash
work=$(mktemp -d)
python3 -B tools/demo_fee_review.py --out "$work/review"
jq '.first_failure, [.entries[] | {revision, change, resolved}]' "$work/review/timeline.json"
./target/release/parallax history replay --dir "$work/review/history" \
  --include-source --revision boundary --revision corrected
```

Keep the full directory private. It contains the exact source files, manifest, recording, solver queries and witnesses. Use `policy.json` and [`policy-audit.json`](policy-replay.md) for the proposed requirements and their replay, `boundary.json` and `corrected.json` for the CI reports, `path.json` for the candidate comparison at the violating input, and `advice.json` for the suggested edit. Each source check and the advice have a corresponding `-audit.json` result. Two snapshots in `history/` support the final replay without the standalone input files.

A successful walkthrough checks this synthetic scenario. It does not approve a change, authenticate the recording, establish production behavior or check a hosted pull request. See [decision 0075](decisions/0075-fee-review.md).
