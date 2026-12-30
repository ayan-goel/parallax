# Compare restricted Rust functions from Git

Use `parallax revisions` with a trusted verifier, trusted local Git metadata, Rust and Z3. It reads three committed files without checking out either revision. The approved manifest and original function come from the **base**. Only the proposed function comes from the candidate. The nested verification has the same semantics as [comparing local Rust files](decisions/0015-restricted-rust.md).

## Try the fee example

From the repository root, use two paths in the same commit to try both sides of the change.

```sh
parallax revisions --base HEAD --candidate HEAD \
  --spec examples/fees/spec.json --path examples/fees/before.rs \
  --candidate-path examples/fees/after.rs
```

This proves five required claims with exit 0. Change the final path to `examples/fees/threshold.rs` to reproduce the violation of FEE-01 at exactly 100,000,000 cents. The result exits 1. Omitting `--candidate-path` checks the same path in both commits. An unchanged file can still fail a requirement to implement a discount.

## Compare two commits

- Run from the root or select a local repository root with `--repo DIR`. Use a complete local object database. No clone or fetch is performed.
- Supply a full commit ID, `HEAD` or a fully qualified ref such as `refs/heads/main` for each revision. Use **trusted full commit IDs** for repeatable checks. Names are resolved separately unless identical. Tags must resolve to commits. Short IDs, short branch names and revision expressions are rejected.
- Use literal repository-relative paths with forward slashes. Exclude empty components, dot components, backslashes, tabs and line breaks. Only regular blobs qualify. Supply the new path explicitly on a rename. A deleted file is an unresolved input.
- Select `--spec` and `--path` from protected configuration. A candidate change to the manifest cannot relax this check. This command does not approve a proposed policy or detect which files need verification. Review policy edits separately with [review-spec](incremental-verification.md#2-review-the-requirements-themselves).
- The verifier accepts up to 1 MiB per blob. The [restricted grammar](decisions/0024-branch-returns.md) admits up to 16 KiB of Rust per function. Each Git invocation has a ten-second deadline. The Z3 query budget is `--timeout-ms 5000` by default. There is no provider call.

For an optional GitHub step summary, revision-bound annotations and pinned replay arguments, use [`--ci`](ci.md).

## Read the report

The JSON target `git_revisions` v1 includes the decision, exit code and full `comparison` of target `restricted_rust` v1. Read `comparison.results` for each ID, `comparison.replays` for compiled observations and `comparison.report` for nested model evidence when available. Read `spec`, `base` and `candidate` for each resolved commit ID, path, Git blob ID and SHA-256 digest of the bytes supplied to the parser.

The command returns the original source verification exit code. A comparison that could not start has `comparison` set to null, the requested selectors and a diagnostic. Missing commits or paths, invalid selections and invalid manifests exit 2. Git failures, process deadlines and oversized blobs exit 3. No missing input is replaced with a working-tree file. The decision covers the selected function and policy only. Neither repository-wide coverage nor trustworthy authorship follows from these identities.

Use [Git evidence replay](git-audit.md) to audit a saved comparison with independently selected commits and paths. Keep the exact source objects and the original query budget.

## Review committed requirements separately

Use the same two immutable commit IDs as the code check. Run from the repository root or add `--repo DIR`. The example compares two files at one commit because the fee fixtures contain both the approved manifest and a proposed weaker one.

```bash
set -eu
commit=$(git rev-parse HEAD)
work=$(mktemp -d)
status=0
parallax review-spec --base "$commit" --candidate "$commit" \
  --baseline-spec examples/fees/spec.json --spec examples/fees/weakened.json \
  --format json > "$work/policy.json" || status=$?
test "$status" = 2
jq '.review.claims[] | select(.id == "FEE-01") |
    {changes, approval_retained, lost: [.checks[] |
     select(.purpose == "lost_coverage") | .witness.inputs]}' "$work/policy.json"
```

Expect lost coverage for an enterprise merchant at exactly 100,000,000 cents. A copied approval flag cannot cover the change. Use the same path twice when the manifest did not move. Supply both revision selectors or neither. Without them the existing `review-spec` command compares local files.

The `git_spec_review` v1 envelope preserves the [full review](incremental-verification.md#2-review-the-requirements-themselves) and records the commit ID, path, blob ID and exact digest for each available file. Exit 0 means the approved claims retained approval. Exit 2 includes changed, invalid, incomplete or missing policy. Exit 3 covers tool errors and oversized blobs. If the review could not start, `review` is null. Protect the invocation and filenames. Never use a proposed policy to replace the base in the separate source check. See [decision 0072](decisions/0072-git-policy.md).

Use [policy replay](policy-replay.md) with the original selectors to recheck the witnesses and both object identities.

## Fallible methods

Use [revisions --fallible](fallible-rust.md#compare-commits-under-the-base-policy) for closed tuple wrappers returning Result. It keeps the original policy and supports explicit renames, compiled observation checks and replay. The ordinary CI renderer accepts only ordinary source comparisons.

For [shared trait comparisons](fallible-rust.md#use-a-separate-trait-crate), `--trait-file PATH` reads one declaration from the same resolved base commit as the policy. Changing the candidate's trait file cannot change the contract. Replay requires its original commit and path.
