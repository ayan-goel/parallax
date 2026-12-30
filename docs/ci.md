# Report a pull request check

Use [Git revision comparison](revisions.md) with `--ci` to obtain one JSON document containing the full report, a readable GitHub step summary and a separate array of annotations. This option never contacts GitHub or starts a provider. It preserves the [source decision and exit code](../SPEC.md#4-evidence-and-release-policy).

For multiple scalar or fallible checks, use the [repository workflow](repository.md#use-in-a-local-ci-job) with a protected configuration and an independently installed binary.

## Try locally

Run from the repository root with the release binary on PATH, Git, Z3, Rust and jq. The threshold regression returns 1. Save the status before rendering anything.

```sh
status=0
parallax revisions --ci --base HEAD --candidate HEAD \
  --spec examples/fees/spec.json --path examples/fees/before.rs \
  --candidate-path examples/fees/threshold.rs > target/fee-ci.json || status=$?
jq -r '.summary_markdown' target/fee-ci.json
jq '.annotations | map(del(.command))' target/fee-ci.json
test "$status" = 1
```

Look for FEE-01 and the compiled fee pair at 100,000,000 cents of prior volume. Try `after.rs` for an approved result or `unsupported.rs` for an unsupported source with a candidate location. Use the exact repository containing the recorded commits to rerun `replay_argv`. Supply the array as separate arguments, without a shell.

## Read the CI envelope

The new target is `git_revisions_ci` v1. Its `decision` and `exit_code` match `report`, the original Git comparison. The summary lists each ID, revision, approval, role and source outcome. It includes available guards, open items, scope, trusted assumptions, violation witnesses and rerun instructions. The nested model can disagree with source confirmation. Keep the outer decision. Unresolved inputs have a diagnostic and no pinned replay.

An annotation includes the commit, path, line, level and an escaped workflow command. A parser rejection with an explicit candidate location produces one warning. An approved required refutation whose assertion refers to the candidate output produces one error per ID at the candidate function declaration. That line identifies the function. A pairwise violation alone cannot identify the faulty expression. Base-only claims, unlocated findings and paths outside the supported annotation alphabet stay in the summary.

Use the array once per invocation. Repeated runs recompute a stable list and never append to a prior file. The CLI has no remote state. It cannot deduplicate across independent jobs or previously published checks.

## Example for a public repository

This example checks the pull request **merge commit** against the protected base. Use a trusted, enforced workflow definition and an isolated runner. A workflow that the pull request can replace cannot enforce a release gate. Never execute a proposed build script or load a job from the candidate branch. Configure paths and the reviewed policy in the trusted workflow. Adapt the fee example to your project.

```yaml
name: Check the fee change
on: pull_request
permissions:
  contents: read
jobs:
  verify:
    runs-on: ubuntu-latest
    timeout-minutes: 15
    env:
      BASE_SHA: ${{ github.event.pull_request.base.sha }}
    steps:
      - uses: actions/checkout@v6
        with:
          ref: ${{ github.event.pull_request.base.sha }}
          persist-credentials: false
      - name: Build the protected verifier
        run: |
          sudo apt-get update
          sudo apt-get install -y jq z3
          rustup toolchain install 1.88 --profile minimal
          cargo +1.88 build --locked --release -p parallax-cli
      - name: Read the merge commit and check the approved policy
        shell: bash
        run: |
          set -euo pipefail
          git fetch --no-tags --no-recurse-submodules --depth=1 origin "$GITHUB_SHA"
          report="$RUNNER_TEMP/parallax.json"
          status=0
          ./target/release/parallax revisions --ci \
            --base "$BASE_SHA" --candidate "$GITHUB_SHA" \
            --spec examples/fees/spec.json --path examples/fees/before.rs \
            --candidate-path examples/fees/after.rs > "$report" || status=$?
          jq -e --argjson status "$status" --arg base "$BASE_SHA" --arg sha "$GITHUB_SHA" '
            .target == "git_revisions_ci" and .version == 1 and
            .exit_code == $status and .report.exit_code == $status and
            .decision == .report.decision and
            ((.report.comparison == null and $status >= 2) or
             (.report.spec.commit == $base and .report.base.commit == $base and
              .report.candidate.commit == $sha))' "$report" > /dev/null || exit 3
          jq -r '.summary_markdown' "$report" >> "$GITHUB_STEP_SUMMARY"
          jq -r --arg sha "$GITHUB_SHA" '.annotations[] | select(.commit == $sha) | .command' "$report"
          exit "$status"
```

This template assumes the public merge object can be fetched without credentials, including for fork proposals. It requires no repository secrets or write permissions. A failed fetch must stop the job. For private repositories, provide the objects through an independently trusted read-only checkout. Keep the compiler and solver in the trusted workspace. Pin third-party actions to reviewed revisions under your policy.

Only render outputs produced by this trusted process in the current job. Never execute a command from a downloaded report, print untrusted fields as runner commands, or interpolate candidate data into shell source. Emit annotations only on the revision being checked. GitHub imposes step summary and annotation limits and can omit annotations outside the visible diff. Keep the complete report under your evidence retention policy. It may contain sensitive policy details and witness values.

To inspect proposed policy changes as a separate check, run [Git policy review](revisions.md#review-committed-requirements-separately) with the same exact base and candidate IDs. Keep both results. A policy review cannot authorize a source change.

Use [`revisions --audit FILE --ci`](git-audit.md) to check saved summaries, annotations and replay arguments against the original Git comparison. Never run commands from an untrusted report.
