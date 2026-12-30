# Milestone 2 · Which proofs need another check?

The [impact command](decisions/0012-impact.md) implements stage 1. The [verification path](architecture.md#model-verification-path) still runs fresh. Stage 2 adds [approval checks](decisions/0013-review.md). Stage 3 implements [local reuse](decisions/0014-local-reuse.md).

```sh
parallax impact --spec examples/fees/spec.json --before examples/fees/correct.json \
  --after examples/fees/threshold.json --format json
```

Use `--after-spec` to include manifest edits and `--timeout-ms` to change the per-query budget. The default text view shows the first dependency difference. JSON includes the full fact graphs, actual per-claim outcomes and both underlying reports.

## 1. Explain dependency changes

Use [the same manifest](../examples/fees/spec.json) and change the calculation from [strict](../examples/fees/correct.json) to [inclusive](../examples/fees/threshold.json) eligibility. Keep every requirement in manifest order. Run both models in full through the existing verifier.

| ID | Dependency path | Prediction for the edit | Fresh threshold result |
| --- | --- | --- | --- |
| FEE-01 | Preservation → new fee → eligibility | Rerun | Refuted |
| FEE-02 | Discount rate → new fee → eligibility | Rerun | Proven |
| FEE-03 | Baseline → old fee and reference → amount | Potentially reusable | Proven |
| FEE-04 | Fee limits → new fee → eligibility | Rerun | Proven |
| FEE-05 | Definedness → new fee → eligibility | Rerun | Proven |

A changed dependency can leave an outcome unchanged. FEE-02 still holds because the approved discount region excludes equality. Its calculation depends on the edited comparison, so the conservative prediction is to rerun it. FEE-03 does not read the new fee at all. In the experiment it must still run.

Validate all bindings, even unused ones, before tracing dependencies. Walk backward through resolved references, types, checked casts, control flow, strict Boolean operands and definedness. Include both conditional branches. Distinguish what makes a guard feasible from what establishes a violation.

Produce a separate versioned diagnostic with ID, revision, query purpose, dependencies before and after, first differing fact, predicted action and reason, fresh outcome and actual solver calls. Preserve exact v1 reports. Do not infer stability from node numbers, the outcome alone or a query suffix that depends on a shared prefix.

**Acceptance.** Check the table against fresh runs. Verify full dependency paths, stable ordering, the 40-cent [replay](../README.md#try-the-fee-comparison) and unchanged strict decisions. Mutate a shared helper, guard, type, approval and unrelated binding independently. Include a malformed unused binding. Any unsupported prediction must fall back to fresh work. One unjustified reuse prediction blocks activation.

## 2. Review the requirements themselves

The deliberately [weakened manifest](../examples/fees/weakened.json) copies the approval flag while dropping enterprise customers at equality from the preservation rule. Treat it as an untrusted proposal. Each command below returns 2.

```sh
parallax review-spec --baseline-spec examples/fees/spec.json --spec examples/fees/weakened.json

parallax verify --baseline-spec examples/fees/spec.json --spec examples/fees/weakened.json \
  --model examples/fees/threshold.json --format json
```

`review-spec --format json` returns `spec_review` v1 with context, file digests, before and after claim content, approval retention, solver checks, replay witnesses and unresolved reasons. The solver inputs are listed in `assignment_order`. Concatenate `smt_prefix` and each check's `suffix` to reproduce its satisfiability query.

Guarded verification returns `reviewed_model` v1 with `exit_code`, `review` and `verification`. The last field is null when review blocks verification. Otherwise it contains the ordinary verification report. Pass a baseline from a trusted revision. Neither command writes approvals. For a newly approved revision, update the protected baseline through review.

Compare old and new manifests before crediting evidence. Show deleted claims, required-to-advisory changes, added assumptions, narrower guards and weaker assertions. Bind approval to both revision and formal content. Recompute release policy whenever approval or required status changes.

On compatible domains, seek an input satisfying the original guard but outside the revised one. Within shared guards, check whether the new assertion can hold while the old one fails. Undefined expressions, incompatible domains and inconclusive checks require visible review. A [drafting or critique agent](agents.md#draft-and-critique) can propose examples but cannot approve changes.

**Acceptance.** Exclude equality from the preservation requirement. Show a lost case at exactly 100,000,000 cents or explicitly mark the comparison unresolved. The altered claim must not inherit approval or turn the failing revision green by itself.

## 3. Reuse only validated evidence

Use a fresh, trusted private directory for this experiment. Keep shared CI caches and pull request artifacts out of this path.

```sh
cache=$(mktemp -d)
parallax verify --cache-dir "$cache" --spec examples/fees/spec.json --model examples/fees/correct.json
parallax verify --cache-dir "$cache" --spec examples/fees/spec.json --model examples/fees/correct.json
parallax verify --cache-dir "$cache" --spec examples/fees/spec.json --model examples/fees/threshold.json
parallax verify --cache-dir "$cache" --fresh --spec examples/fees/spec.json --model examples/fees/correct.json
```

Expect ten, zero, eight and ten solver queries respectively, excluding the version probe on every invocation. The third command exits 1. Only the independent baseline proof is reused on that edit. A second run of the faulty variant must recheck the violation. Omit `--cache-dir` to return to ordinary v1 full-model verification.

Introduce an opt-in trusted local cache with versioned entries, atomic writes, corruption checks and an explicit fresh-run path. Generate deterministic, self-contained queries with stable symbols and complete input bounds. Compare these against the full encoding. Preserve the original bytes and provenance of any reused proof. Never combine an old suffix with a new prefix.

Only identical, supported, fully proven obligations qualify. Revalidate feasibility in the current interpreter. Recompute refutations and inconclusive results. Missing evidence, changed semantics, tool versions or settings, untrusted storage and unresolved dependencies force fresh checks. Respect a zero budget, validate the manifest and require tool availability even on a hit. Contradictory definitive evidence disables the affected reuse and triggers the existing error policy.

**Acceptance.** Test repetition, threshold edit, reversion, tool changes, reordering, assumption changes, damaged evidence and disabled caching. Compare decisions and each claim with a full run. Count real solver invocations, invalidations, stale results and total time including lookup and validation. Different legal witnesses are acceptable. Report slowdowns as well as savings. Follow the [evaluation guide](evaluation.md).

Use a dedicated private directory on a local Unix filesystem. [Store coordination](decisions/0026-store-coordination.md) reserves proof and staging filenames, evicts oldest entries above 64 MiB or 4,096 entries and retains quarantine records indefinitely. A contradictory fresh check exits 3. Subsequent requests for that key in the same store also exit 3, including `--fresh`. Preserve the conflicting reports and directory for investigation. A separate fresh run cannot resolve that conflict by itself.

Even after a hit, another claim’s sample can expose a contradiction. The hit and query counts still describe work performed. Check the final decision and preserve the conflicting report and [quarantine marker](decisions/0069-cross-claim.md).

[Concurrent cold checks](decisions/0046-cold-conflicts.md) also retain a small record of an infeasible guard or a satisfiable violation query under the same key. These entries count toward eviction. They always require fresh verification. Upgrade all writers together and keep the original reports. A conflict can be detected only while the other result remains available.

## Find affected state guarantees

Supply one `--system` for both revisions. Parallax expands each manifest using the reset and transition obligations from [induction](state-replay.md). The same input partition and invariant apply on both sides. Use `--after-spec` for a changed business specification that still satisfies this interface. Use [state history](history.md#replay-an-induction-history) to distinguish changes of system across snapshots.

Run from the repository root with Bash, the release binary, Z3 and jq on PATH.

```bash
set -eu
d=examples/receipt-retirement
args=(impact --system "$d/system.json" --spec "$d/spec.json"
      --before "$d/safe.json" --after "$d/closed-only.json")
parallax "${args[@]}"
parallax "${args[@]}" --format json |
  jq -e '.target == "state_impact" and .release_authority == false and
         .impact.before.decision == "pass" and .impact.after.decision == "fail" and
         [.impact.claims[] | select(.action == "rerun") | .id] == ["RET-05","IND-STEP"] and
         ([.impact.claims[] | select(.prediction_validated == true)] | length == 9) and
         .impact.before_solver_calls == 22 and .impact.after_solver_calls == 22'
```

The [receipt cleanup edit](../examples/receipt-retirement/README.md) changes `clear`, which the next receipt depends on. The retention rule and the inductive step both need fresh evidence. Reset remains independent. All nine other predictions agree with the fresh results on this example. This diagnostic runs all 44 queries. It neither consults a store nor saves solver work.

The `state_impact` v1 envelope records the system and original specification digests for both sides. The nested `impact` report includes the expanded digests, dependencies, forecasts, outcomes and actual solver calls. Keep original and expanded inputs within 1 MiB each. Exit 0 means both checks completed without a contradictory prediction. Inspect both decisions for regressions. Incomplete or invalid work exits 2 and file errors, tool failures or a contradiction exit 3. See [decision 0094](decisions/0094-state-impact.md).

## Compare models at two Git revisions

Choose a trusted base for `--spec`, `--before` and optionally `--system`. The candidate supplies only `--after`. A proposal cannot change the comparison by editing its own specification or invariant. Use the candidate's new path for a rename.

Run from the repository root with Git, the release binary, Z3, jq and Bash. The example compares different model files at the same committed revision. Replace the two commit selectors independently for a real comparison.

```bash
set -eu
commit=$(git rev-parse HEAD)
args=(impact --repo . --base "$commit" --candidate "$commit" --format json)
d=examples/receipt-retirement
parallax "${args[@]}" --spec "$d/spec.json" --system "$d/system.json" \
  --before "$d/safe.json" --after "$d/closed-only.json" |
  jq -e --arg id "$commit" '.target == "git_impact" and .system.commit == $id and
    .spec.commit == $id and .after.sha256 == .impact.after.model_sha256 and
    [.impact.claims[] | select(.outcome == "refuted") | .id] == ["RET-05","IND-STEP"]'
d=examples/fees
parallax "${args[@]}" --spec "$d/spec.json" --before "$d/correct.json" --after "$d/threshold.json" |
  jq -e '.system == null and .impact.before.decision == "pass" and .impact.after.decision == "fail"
    and [.impact.claims[] | select(.outcome == "refuted") | .id] == ["FEE-01"]'
```

The `git_impact` v1 report identifies each selected object by commit, repository-relative path, blob ID and SHA-256. The nested `impact` holds both fresh runs and the per-claim predictions. Use full commit IDs to repeat the comparison after a branch advances. See [local Git selection](revisions.md) for allowed refs and paths. No checkout or working-tree fallback occurs.

Git mode excludes `--after-spec`. Use [policy review](revisions.md#review-committed-requirements-separately) to inspect a proposed requirement change separately. A completed diagnostic exits 0 even on a detected regression. Missing inputs, unsupported paths and incomplete verification return 2. Git or solver failures and contradicted predictions return 3. No cached proof or release decision is issued. See [decision 0098](decisions/0098-git-impact.md).
