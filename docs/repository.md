# Check your repository

Use `check-repo` to run several approved comparisons with one command. Parallax reads a small configuration from a trusted base commit. The proposal supplies the new Rust files. No checkout, project build script, provider, upload or network access is required.

## Try it with the examples

Build the trusted release binary and put Git, Rust 1.88 and Z3 on PATH. This example uses distinct file paths at the same commit so you can reproduce it from a clean checkout.

```bash
set -eu
p=target/release/parallax
rev=$(git rev-parse HEAD)
args=(check-repo --base "$rev" --candidate "$rev" --config examples/repository.json)
"$p" "${args[@]}"
work=$(mktemp -d)
"$p" "${args[@]}" --format json > "$work/report.json"
jq -e '.exit_code == 0 and ([.checks[].id] == ["fees","balance","transfer"])' "$work/report.json"
"$p" "${args[@]}" --audit "$work/report.json" --format json > "$work/audit.json"
jq -e '.exit_code == 0 and .saved_exit_code == 0 and (.checks | length == 3)' "$work/audit.json"
```

The [configuration](../examples/repository.json) checks a fee change, a debit with private helpers and a transfer implementing a shared trait. A comparison uses the requested files even when Git records no change between the two trees. This matters when an intentional change is required.

## Draft a first check

Start with one small deterministic function or method, committed in the repository. `init-check` reads only local Git objects. It needs no compiler, solver or model login. It prints a proposed configuration and policy to stdout. Neither file is installed or approved.

Try the command on this repository from its root. The files below go into a new temporary directory for review.

```bash
set -eu
p=target/release/parallax
work=$(mktemp -d)
"$p" init-check --path examples/fees/before.rs --id fees > "$work/draft.json"
mkdir "$work/policy"
jq -e '.config' "$work/draft.json" > "$work/.parallax.json"
jq -e '.spec' "$work/draft.json" > "$work/policy/fees.json"
jq -e '.requirements | length == 1 and all(.[]; .required and (.approved == false))' "$work/policy/fees.json"
```

For another project, pass `--repo "$repo"`, its repository-relative `--path`, and a stable `--id`. The default base is `HEAD`. Use `--base` for another full commit ID or full ref. Add `--trait-file` for a [separate trait crate](fallible-rust.md#use-a-separate-trait-crate).

The proposal uses the same path for both revisions. Its configuration suggests `policy/<id>.json`. Keep the proposed check entry separate from any existing configuration until review. The draft has one required equality per output, including result tags and custom error codes when present. The method receiver is the first input. Signed inputs and outputs retain their exact bit patterns. Unused scalar parameters lose a single leading underscore so a proposed method can use them later.

**Equality only covers a refactor.** Check whether the original behavior is correct. Review the input units, valid domain, rounding, overflow rules and which changes are permitted. An authorized discount needs a specific rule for the discount and a preservation rule elsewhere. The [fee policy](../examples/fees/spec.json) illustrates the difference. Do not approve a rule just because its solver query succeeds.

You can see the mismatch before approving anything. The proposed discount changes behavior, so the generated equality is refuted. The overall decision remains incomplete because the rule is unapproved.

```bash
code=0
"$p" compare --base examples/fees/before.rs --candidate examples/fees/after.rs \
  --spec "$work/policy/fees.json" --format json > "$work/preview.json" || code=$?
test "$code" -eq 2
jq -e '.decision == "incomplete" and .results[0].outcome == "refuted" and
       .results[0].approved == false' "$work/preview.json"
```

For a wrapper, use [compare-results](fallible-rust.md) with the proposed policy. Obtain independent review of the exact requirements before committing the approved policy and configuration to a trusted base. A draft's source digest records what was inspected. It confers no approval. See [decision 0119](decisions/0119-init-check.md).

## Set up a consumer repository

Use the installed Parallax binary outside its source tree. Keep it and the Rust toolchain in a trusted workspace. In the consumer repo, add a `.parallax.json` file alongside your reviewed policies on the protected base branch. For example, a project with two rules could use the following.

```json
{
  "version": 1,
  "checks": [
    {"id":"fees","kind":"function","spec":"policy/fee.json","path":"src/fee.rs"},
    {"id":"send","kind":"result","spec":"policy/send.json","path":"src/transfer.rs","trait_file":"src/contract.rs"}
  ]
}
```

- Use `function` for a [standalone scalar function](decisions/0015-restricted-rust.md) and `result` for a [closed wrapper](fallible-rust.md). Only `result` accepts a `trait_file`. Use [graph](#include-a-caller-with-several-helpers) for explicit call graphs.
- Each `spec` is a separate [v1 requirements file](model-format.md). Review intent, domain, guard coverage and approval independently. The verifier trusts the selected base, files, Git metadata and approval flags. Protect who can change them.
- Set `path` to the source path in both commits. Add `candidate_path` for an explicit rename or a separate proposed file. Use literal repository-relative paths up to 4,096 UTF-8 bytes. No globs, parent traversal or symlink targets.
- Specify 1–16 checks. Give each a unique ID of 1–64 ASCII letters, digits, hyphens or underscores. Extra fields and duplicate keys are rejected.

Run from a trusted working directory. Both Git objects must already exist locally. Use independently selected commit IDs for review and replay.

```bash
base=$(git -C "$repo" rev-parse refs/heads/main)
tip=$(git -C "$repo" rev-parse HEAD)
parallax check-repo --repo "$repo" --base "$base" --candidate "$tip"
```

For a work-in-progress branch where the base has advanced, select the intended comparison point explicitly. No merge base is inferred. A configuration that exists only in the proposal or working tree cannot select checks.

## Read the result

All entries run serially, including unchanged source and later entries after a failure. Each comparison uses the same protected commit for the configuration, policy, original source and optional trait. Missing objects stay unresolved. The text output identifies the check, scope, claim IDs, approval status, outcomes and available witnesses. For fallible methods, the per-claim rows show model outcomes. The overall check also requires compiled agreement to pass.

| Exit | Meaning |
| --- | --- |
| 0 | Every listed comparison passed, with no outstanding path or policy reviews |
| 1 | An approved required property was refuted |
| 2 | A comparison was incomplete, the selection was invalid or review is needed |
| 3 | A tool, file operation or evidence budget failed |

Priority is 3, 1, 2, 0. An incomplete comparison cannot hide a confirmed regression. A tool failure takes precedence. A result covers only the configured comparisons. It never authorizes release.

`changed_controls` lists changed configuration, policy and trait paths. Review these separately before trusting another baseline. `uncovered_rust` lists changed paths ending in `.rs` outside the selected candidate sources. A deleted old path is accounted for by an explicit rename only. Editing the old file as well as the new one leaves the old file uncovered. Both lists prevent a pass. Other changes count toward `changed_files` but have no inferred semantics. This is path accounting. It cannot establish how a crate builds, which paths are reachable or whether a change to a dependency, build script input or configuration affects deployment.

## Use in a local CI job

Run from a trusted job with a trusted binary, protected base ID and preloaded objects. Keep reports private because they contain source identities, requirements and concrete observations. The command below preserves the comparison exit even when the report is successfully audited.

```bash
set -eu
umask 077
out=$(mktemp -d)
args=(check-repo --repo "$repo" --base "$base" --candidate "$tip" --format json)
status=0
parallax "${args[@]}" > "$out/report.json" || status=$?
jq -e --argjson expected "$status" '.target == "repository_check" and
  (.version == 1 or .version == 2) and .exit_code == $expected and .release_authority == false' "$out/report.json" >/dev/null || exit 3
if [ "$status" -eq 0 ]; then
  parallax "${args[@]}" --audit "$out/report.json" > "$out/audit.json" || exit 3
  jq -e '.saved_exit_code == 0 and .exit_code == 0' "$out/audit.json" >/dev/null || exit 3
fi
exit "$status"
```

The JSON contains the pinned selection and full nested Git reports. Preserve the exact audit inputs, including the timeout (5,000 ms per solver query by default). A `repository_replay` exit 0 reproduces the saved outcome. Inspect `saved_exit_code`. A reproduced regression remains a failure. A report with outstanding path review can replay if every nested comparison was conclusive. Missing, incomplete or errored comparisons cannot be audited as proof. The Git change list is capped at 1 MiB, and the complete JSON report at 16 MiB. See [decision 0118](decisions/0118-repository-checks.md).

## Include a caller with several helpers

Use a `graph` entry when you already have a [reviewed graph](graph-sources.md) covering the selected caller and its helper contracts. The graph policy comes from the base. The caller and every helper come from the candidate. The ordinary graph checker inspects caller wiring and runs each restricted helper separately. It does **not** execute the caller or prove which functions a full crate would link.

The [payment configuration](../examples/repository-graph.json) uses `spec` for the graph path, `path` for the candidate caller and `helpers` for an array of contract IDs paired with candidate source paths. Each ID must occur exactly once. Supply explicit paths even if a helper moved. The comparison checks the candidate against the base model, so this kind has no separate `candidate_path` or `trait_file`. Deletions remain visible as uncovered paths. A changed graph policy always requires review.

```bash
set -eu
p=target/release/parallax
rev=$(git rev-parse HEAD)
work=$(mktemp -d)
args=(check-repo --base "$rev" --candidate "$rev" --config examples/repository-graph.json)
"$p" "${args[@]}" --format json > "$work/check"
jq -e '.version == 2 and .exit_code == 0 and
  (.checks[0].report | .caller.matches and .caller_executed == false and
   (.helpers | keys == ["CAP","MERCHANT","RESERVE","SUM"]))' "$work/check"
"$p" "${args[@]}" --format json --audit "$work/check" > "$work/audit"
jq -e '.saved_exit_code == 0 and (.checks[0].audit.helper_audits | length == 4)' "$work/audit"
```

A list containing at least one graph emits `repository_check` v2. Scalar and Result comparisons may share the list. The combined audit remains `repository_replay` v1 and includes the original graph audit under the corresponding check. Inspect each helper even when the model passes. The payment example's [one-cent discrepancy](graph-sources.md) can leave the model unchanged while refuting the compiled helper. See [decision 0120](decisions/0120-repository-graphs.md).
