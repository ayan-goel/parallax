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

- Use `function` for a [standalone scalar function](decisions/0015-restricted-rust.md) and `result` for a [closed wrapper](fallible-rust.md). Only `result` accepts a `trait_file`.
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
  .version == 1 and .exit_code == $expected and .release_authority == false' "$out/report.json" >/dev/null || exit 3
if [ "$status" -eq 0 ]; then
  parallax "${args[@]}" --audit "$out/report.json" > "$out/audit.json" || exit 3
  jq -e '.saved_exit_code == 0 and .exit_code == 0' "$out/audit.json" >/dev/null || exit 3
fi
exit "$status"
```

The v1 JSON contains the pinned selection and full nested Git reports. Preserve the exact audit inputs, including the timeout (5,000 ms per solver query by default). A `repository_replay` exit 0 reproduces the saved outcome. Inspect `saved_exit_code`. A reproduced regression remains a failure. A report with outstanding path review can replay if every nested comparison was conclusive. Missing, incomplete or errored comparisons cannot be audited as proof. The Git change list is capped at 1 MiB, and the complete JSON report at 16 MiB. See [decision 0118](decisions/0118-repository-checks.md).
