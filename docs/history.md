# Track model, state and source evidence across revisions

Use `history archive` to keep a local copy of a standalone [model report](model-format.md), its manifest and the checked model. You can also archive an [induction proof](#replay-an-induction-history) with its system or a [restricted Rust comparison](source-replay.md) with both source files. Use `history replay` to recheck a caller-ordered sequence. Both commands are diagnostics. They never authorize a release.

Choose `--model FILE` for standalone verification, add `--system FILE` for induction, or choose the pair `--base FILE --candidate FILE`. [Mixed options](decisions/0054-input-modes.md) exit 2 before any file access.

## Replay a regression and a fix

Run this Bash example from the repository root with the release binary and Z3 on PATH. Each run uses a new private directory. The example deliberately verifies a model that discounts the exact threshold and expects exit 1 for that revision.

```bash
set -eu
work=$(mktemp -d)
for rev in base bug fixed; do
  model=examples/fees/correct.json
  expected=0
  if [ "$rev" = bug ]; then
    model=examples/fees/threshold.json
    expected=1
  fi
  code=0
  parallax verify --spec examples/fees/spec.json --model "$model" \
    --format json > "$work/report.json" || code=$?
  test "$code" = "$expected"
  parallax history archive --dir "$work/history" --revision "$rev" \
    --spec examples/fees/spec.json --model "$model" --report "$work/report.json"
done
parallax history replay --dir "$work/history" \
  --revision base --revision bug --revision fixed
```

The first failure is `bug` with ID `FEE-01`. Its saved verification is still a failure. The third row resolves that ID under the same manifest and settings. Successful replay exits 0. The output includes per-claim revisions, outcomes and approval flags, input identities, settings and replay diagnostics. Keep the history directory private. It contains the complete inputs, queries and any concrete witnesses.

## Replay a restricted Rust comparison

Run this Bash example from the repository root with the release binary, Z3, `rustc` and a native linker on PATH. The first candidate contains a threshold error. The next corrects it against the same baseline function. Keep the source archive private.

```bash
set -eu
work=$(mktemp -d)
for rev in threshold after; do
  pair=(--spec examples/fees/spec.json --base examples/fees/before.rs
        --candidate "examples/fees/$rev.rs")
  code=0
  parallax compare "${pair[@]}" --format json > "$work/report.json" || code=$?
  if [ "$rev" = threshold ]; then test "$code" = 1; else test "$code" = 0; fi
  parallax history archive --dir "$work/history" --revision "$rev" \
    "${pair[@]}" --report "$work/report.json"
done
parallax history replay --dir "$work/history" --include-source \
  --revision threshold --revision after
```

Expect `FEE-01` on the first row and `fix` on the second. Each source row records `base_sha256` and `candidate_sha256`, source settings and a [complete audit](source-replay.md#read-the-result), including compiled observations. The new `--include-source` flag permits compilation and execution of the restricted harness in a trusted archive. It also permits model entries. Without it a source snapshot is a gap and no compiler starts.

## Supply the order and expected budgets

- Use 1–64 ASCII letters, digits, hyphens or underscores per revision label. A commit hash is a useful label. Parallax does not check the label against Git.
- Supply 1–32 distinct labels to replay in chronological order. No labels are inferred from file timestamps or directory contents. A skipped label cannot be detected. Include missing and rejected runs explicitly to preserve gaps.
- The default query budget is 5,000 ms. Provide `--timeout-ms` at archival and replay for another budget. On replay give one common budget or repeat the option once per label in the same order. For example, `--revision a --revision b --timeout-ms 5000 --timeout-ms 6000`. Saved reports cannot set the execution budget.
- The archive accepts model-only v1 and v2 reports up to 16 MiB and inputs up to 1 MiB each. Supply the exact input bytes. A v2 report can contain reused proofs. Replay checks each claim afresh without opening the proof store. Plain `compare` v1 reports use the same report and manifest limits with a 16 KiB limit per Rust file. Reviewed, Git, CI and composition wrappers are unsupported.

## Interpret the timeline

`first_failure` records the first **observed** replay-confirmed failure in the supplied order and the sorted IDs of approved required refutations. It can be the first row. An earlier gap prevents claims about when the bug actually started. Advisory findings and unapproved claims remain visible in `claims`.

| Change | Meaning |
| --- | --- |
| `baseline` | First revision, complete and replayed. |
| `target_changed` | The adjacent snapshots have different targets (model, state or Rust). |
| `system_changed` | The original system bytes changed, including invariant edits. This takes precedence over changes in settings and requirements. |
| `baseline_changed` | The original Rust function bytes changed. |
| `requirements_changed` | The exact specification digest changed, even if only formatting changed. |
| `settings_changed` | The report version, engine, solver, timeout or forced-fresh mode differs. Source settings also include the frontend version, compiler identity and flags. Historical cache hits do not count as settings. |
| `requirements_and_settings_changed` | Both comparisons differ. |
| `regression`, `fix`, `mixed`, `unchanged` | Comparable adjacent revisions gained failures, resolved failures, did both, or kept the same set. A fix can leave unrelated failures. Inspect `new_failures`, `resolved` and `failures`. |
| `incomplete` | All saved claim outcomes replayed, but release policy was incomplete, for example due to missing approval. |
| `gap` | Evidence was missing, malformed, unsupported, inconsistent, or replay failed. |
| `after_gap` | A complete replay after a gap or incomplete decision starts a new baseline. |

A verifier timeout or an unsupported calculation cannot produce an auditable snapshot. Archival rejects that report and leaves the label unused. For the example above, replaying `--revision bug --revision timed-out --revision fixed` with no `timed-out` snapshot gives a gap, followed by `after_gap` instead of a fix. A missing solver, a solver version change or a timeout mismatch also prevents comparison when replay cannot confirm the original evidence.

## Storage and exits

Use a dedicated directory under an existing trusted parent. On Unix, the directory and entries must be user-owned and private. Parallax creates a missing directory and publishes `revision-LABEL.json` only after a successful [evidence audit](decisions/0025-evidence-replay.md). Repeating a label cannot overwrite the first snapshot. A changed report, even an extra space inside the stored report string, fails the [snapshot checksum](decisions/0034-history.md) before any solver query. The [source snapshot format](decisions/0043-source-history.md) binds the same label to both original functions. The checksum detects accidental corruption. A writer able to replace a snapshot can also recompute the checksum. Protect the storage and keep trusted receipts separately.

Both commands emit v1 JSON diagnostics with `release_authority: false`. Archival exits 0 when it publishes a replayable snapshot, including a saved failure or policy-incomplete result. Replay exits 0 when all listed snapshots replay with complete decisions. Invalid or unsupported evidence, duplicate labels, replay gaps and incomplete timeline entries exit 2. Execution failures and contradictory solver evidence exit 3 and take precedence. CLI parsing and file access errors can print a diagnostic before any JSON exists.

## Replay an induction history

Run in Bash with Z3, jq and the release binary on PATH. The second revision deliberately permits a duplicate credit. The third restores the original transition model.

```bash
set -eu
work=$(mktemp -d)
d=examples/refunds
inputs=(--spec "$d/spec.json" --system "$d/system.json")
for label in original duplicate restored; do
  model="$d/correct.json"
  if [ "$label" = duplicate ]; then model="$d/double.json"; fi
  status=0
  parallax induct "${inputs[@]}" --model "$model" --format json > "$work/proof" || status=$?
  if [ "$label" = duplicate ]; then test "$status" = 1; else test "$status" = 0; fi
  parallax history archive --dir "$work/store" --revision "$label" \
    "${inputs[@]}" --model "$model" --report "$work/proof" > "$work/$label.json"
done
parallax history replay --dir "$work/store" --include-state \
  --revision original --revision duplicate --revision restored > "$work/timeline.json"
jq '.first_failure, [.entries[].change]' "$work/timeline.json"
```

Expect REF-05 at `duplicate` and the sequence `baseline`, `regression`, `fix`. Every replay reconstructs the seven ordinary requirements plus IND-BASE and IND-STEP. Inspect `system_sha256`, the original `spec_sha256` and the generated `expanded_spec_sha256`. The [state audit](state-replay.md) checks all three identities and replays each obligation. Replay success preserves the historical failure. A failed induction step alone cannot establish reachability from reset.

Use `--include-state` for state snapshots. Both v1 and [isolated v2](state-replay.md#reuse-proofs-under-one-fixed-system) reports are accepted. Switching verification modes or forced-fresh settings prevents a fix or regression classification. Without it the entry is a gap. Use `--include-source` separately if the timeline also contains trusted Rust pairs. The same private directory, label and timeout rules apply. Limit each original document and the regenerated manifest to 1 MiB and the complete report to 16 MiB. See [decision 0066](decisions/0066-state-history.md).
