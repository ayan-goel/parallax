# Review a duplicate refund from the first changed rule to the fix

A worker sends the same 40-cent refund twice. The first delivery pays the customer, then the sender closes. One copy is still pending. If the provider discards the receipt at closure, that copy can pay the customer again.

Run from the repository root with Git, Python 3.9 or later, Rust 1.88 and Z3 on PATH. The default run builds a synthetic recording from the independently checked reference model. It uses no provider, account or API key.

```bash
cargo build --locked --release --workspace
python3 -B tools/demo_state_review.py
```

The [driver](../tools/demo_state_review.py) uses different paths in a single committed [refund example](../examples/receipt-retirement/README.md). It resolves HEAD once. Local edits to the fixtures cannot replace the inputs. The timeline labels describe a synthetic sequence, independent of Git ancestry.

| Step | Evidence |
| --- | --- |
| 1. Check scope and impact | [Review](state-review.md#compare-state-policies-from-git) retains the original system. [Impact](incremental-verification.md#compare-models-at-two-git-revisions) locates RET-05 and IND-STEP. Both fail on the proposed cleanup rule. |
| 2. Check a recorded edit | [State advice](agents.md#ask-for-advice-on-a-state-transition) changes only `clear`. The checker requires all 11 claims and replays both original counterexamples. Independent audit repeats 44 queries. |
| 3. Compare the histories | The [complete traces](trace-comparison.md) show the receipt surviving cleanup at event 5 and the extra 40-cent credit disappearing at event 6. A separate history with an open sender must still credit the original amount exactly once. |
| 4. Verify actual revisions | [Induction](state-replay.md#reuse-proofs-under-one-fixed-system) checks each model in a shared private store. [History](history.md#replay-an-induction-history) reruns all queries during archival and replay, including cache hits. The timeline must identify both the regression and the two resolved claims. |

## Keep the reports

The default run uses temporary storage. Choose a new directory under a trusted parent to keep the files. Existing destinations are refused. With Bash and jq, run the following from the repository root.

```bash
work=$(mktemp -d)
python3 -B tools/demo_state_review.py --out "$work/review"
jq '.first_failure, [.entries[] | {revision, change, resolved}]' "$work/review/timeline.json"
```

Keep the directory private. It includes the exact inputs, reply, suggested model, traces, solver evidence and private stores. Read `impact.json`, `suggestion-audit.json`, `trace-backlog.json`, `trace-open.json` and `timeline.json` in that order. The driver writes only to the new output directory or its temporary workspace.

## Check an existing advisor reply

Optionally pass `--recorded FILE` with the raw reply for this exact synthetic task. Use the [session workflow](agents.md#work-in-an-existing-codex-session) with `advise`, `--system`, the original `spec.json`, `closed-only.json` and target `IND-STEP`. The walkthrough verifies the supplied replacement under the frozen requirements. It additionally rejects any operational read of the permanent journal bit, including in an unused branch. This fixture-specific constraint keeps the independent journal separate from receipt handling.

A successful run demonstrates one synthetic example under the assumption of an exact queue count, permanent closure and atomic events. It does not authorize a release, establish who wrote a recording or justify a timeout-based receipt policy. See [decision 0104](decisions/0104-refund-review.md).
