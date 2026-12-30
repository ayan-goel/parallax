# Reproduce a requirement review

Use `review-spec --audit` with the original baseline, proposed manifest, timeout and saved JSON. The reviewer can check that a proposed requirement lost coverage even if the solver chooses a different valid witness on the new run. Approval stays separate.

Run in Bash with the release binary, Git, jq and Z3 on PATH.

```bash
set -eu
work=$(mktemp -d)
args=(review-spec --baseline-spec examples/fees/spec.json --spec examples/fees/weakened.json --format json)
status=0
parallax "${args[@]}" > "$work/review.json" || status=$?
test "$status" = 2
parallax "${args[@]}" --audit "$work/review.json" > "$work/audit.json"
jq '{exit_code, saved_exit_code, queries_replayed, witnesses_checked, solver_agreement}' "$work/audit.json"
```

Expect audit exit 0 and saved review exit 2. The review still requires independent approval. The audit checks the enterprise case at exactly 100,000,000 cents and repeats three mathematical questions. It tests whether either guard can be undefined, whether the new guard excludes an old input and whether the new assertion permits a previously forbidden observation under both guards.

## Check a review from Git

Continue in the same shell. The example selects separate paths at one commit. For a pull request use the original two pinned commit IDs.

```bash
commit=$(git rev-parse HEAD)
git_args=("${args[@]}" --base "$commit" --candidate "$commit")
status=0
parallax "${git_args[@]}" > "$work/git.json" || status=$?
test "$status" = 2
parallax "${git_args[@]}" --audit "$work/git.json" > "$work/git-audit.json"
jq '{exit_code, saved: .review.saved_exit_code, queries: .review.queries_replayed}' "$work/git-audit.json"
```

For [committed inputs](revisions.md#review-committed-requirements-separately), `git_spec_review_replay` v1 checks both commits, paths, regular blob identities, exact file digests and the outer decision. It embeds `spec_review_replay` v1 under `review`. An advanced branch can invalidate a saved review even when it has identical policy bytes. Use the original commit IDs. No stored path or argument selects the inputs.

## Limits and interpretation

Reports are limited to 16 MiB and each manifest to 1 MiB. Supply the original per-query `--timeout-ms`, default 5,000. A purely structural comparison with no semantic checks needs no solver. Semantic checks require the matching Z3 version. A missing required set, incompatible scope or domain, undefined guard, timeout or malformed witness cannot establish conclusive evidence.

Exit 2 indicates invalid or incomplete evidence. Exit 3 indicates execution failure or a fresh contradiction. Read the saved exit only after a successful audit. The witness outputs are symbolic contract observations. They need not occur in any actual implementation. The [diagnostic](decisions/0081-policy-replay.md) neither authorizes release nor authenticates the reviewer.
