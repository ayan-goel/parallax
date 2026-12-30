# Replay a reviewed report

Use the complete JSON report and supply each review input independently. Protect the invocation, baseline and current policy outside the proposed change. An extracted proof cannot establish which review ran. Keep the original timeout, input bytes and tool versions.

## Try a pass and a regression

Run in Bash from the repository root with the release binary on PATH, Z3 and rustc installed. These examples reuse one synthetic spec as both revisions to demonstrate retained approval. For a change, supply the protected earlier revision as `--baseline-spec` and the proposed revision as `--spec`.

```bash
set -eu
work=$(mktemp -d)
d=examples/fees
spec=(--spec "$d/spec.json" --baseline-spec "$d/spec.json")
model=("${spec[@]}" --model "$d/correct.json" --approval-record examples/agents/approval.json)
parallax verify "${model[@]}" --format json > "$work/model.json"
parallax replay-evidence "${model[@]}" --report "$work/model.json" --format json
```

Expect `approval_matches` and `baseline_matches` to be true and `saved_decision` to be `pass`. The unsigned example trusts the supplied review record.

```bash
pair=("${spec[@]}" --base "$d/before.rs" --candidate "$d/threshold.rs")
status=0
parallax compare "${pair[@]}" --format json > "$work/pair.json" || status=$?
test "$status" -eq 1
parallax replay-evidence "${pair[@]}" --report "$work/pair.json" --format json
```

Here the review is intact and the compiled regression reproduces. The diagnostic exits 0 and `saved_decision` remains `fail`.

## Select the original checks

| Report target, version 1 | Extra replay inputs |
| --- | --- |
| `reviewed_model` or reviewed `restricted_rust` | `--baseline-spec FILE` |
| `approved_model` | `--approval-record FILE` and the baseline if used |
| `signed_model` | The same record and optional baseline plus `--approval-policy FILE --approval-signature FILE` |

Require an unchanged, active policy for [signed approvals](signed-approvals.md). A revoked, expired or replaced policy blocks replay. The recorded check time must fit the policy window and cannot be in the future. It cannot establish when the review was signed. The signature authenticates the record under that policy. It does not authenticate the proof report.

The `reviewed_evidence_replay` v1 response identifies the saved bytes by SHA-256. The three match fields describe the record, authorization and baseline. A null field means the check was absent or never reached. See `diagnostic` for errors and `verification` for the nested [model](model-format.md#replay-a-saved-verification) or [compiled source](source-replay.md) audit. Reports with a rejected baseline have no completed verification to audit.

Exit 2 covers invalid or incomplete evidence and rejected reviews. Exit 3 covers file or tool failures and contradicted solver results. Replay has no release authority. Limit reports to 16 MiB, review inputs, specs and models to 1 MiB each and Rust sources to 16 KiB each. See [decision 0053](decisions/0053-reviewed-replay.md).
