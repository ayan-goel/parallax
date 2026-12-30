# Review a state policy change

A proposed transition system may still say `approved: true` after someone removes its invariant. Compare the full proposal with independently trusted requirements and a trusted system before considering its implementation. No transition model is needed.

Run from the repository root in Bash with the release binary, jq and Z3 on PATH. Keep the business specification unchanged and replace the refund invariant with a constant.

```bash
set -eu
work=$(mktemp -d)
d=examples/refunds
jq '.invariant = {"bool":true}' "$d/system.json" > "$work/weaker.json"
args=(review-spec --baseline-spec "$d/spec.json" --spec "$d/spec.json"
      --baseline-system "$d/system.json" --system "$work/weaker.json" --format json)
status=0
parallax "${args[@]}" > "$work/review.json" || status=$?
test "$status" = 2
jq -e '.system_changes == ["invariant"] and .approval_retained == false and
       [.review.claims[] | select(.approval_retained == false) | .id] == ["IND-BASE","IND-STEP"]' "$work/review.json"
parallax "${args[@]}" --audit "$work/review.json" |
  jq -e '.exit_code == 0 and .saved_exit_code == 2 and
         .review.queries_replayed == 6 and .review.witnesses_checked >= 2'
```

Review each claim's `checks`. The [symbolic comparison](incremental-verification.md#2-review-the-requirements-themselves) can exhibit an invalid reset or a successor that the new obligation would accept. These are arbitrary shared observations. They need not occur in the program. The obligations still require defined state fields even when the invariant is true.

## Read both layers

The `state_review` v1 report retains both original specification and system digests and both typed systems. The nested `review` compares the expanded manifests, including all ordinary claims plus IND-BASE and IND-STEP. It can retain every individual approval even if an input previously held constant across a history becomes an event input.

Use the outer `approval_retained` field. It requires all individual approvals and unchanged system version, revision, approval, ordered state and event fields, and invariant. Whitespace and JSON key order do not change that judgment. The [replay](policy-replay.md) still requires the original bytes.

Supply both system options or neither. State mode accepts local inputs or [two pinned Git revisions](#compare-state-policies-from-git). Each input and each expanded specification must fit 1 MiB. The per-query timeout defaults to 5,000 ms. A report for `--audit` must fit 16 MiB. The audit independently reconstructs both systems and the changed field list, checks every recorded witness and repeats the semantic queries. A structural review can complete without Z3.

A live review exits 0 for retained approval, 2 for required review or invalid input and 3 for file or execution errors. The `state_review_replay` v1 audit exits 0 on consistent reproduction, 2 on invalid or inconclusive evidence and 3 for execution errors or contradictory answers. Inspect `saved_exit_code` after successful replay. Neither command grants approval or authorizes release. See [decision 0096](decisions/0096-state-review.md).

## Require the review before induction

Supply `--baseline-spec` and `--baseline-system` together on `induct`. Use a protected source for these files. A proposed approval flag cannot override the baseline. The checker verifies the same proposed bytes it just reviewed.

Continue in the same shell. The first command must reject the weakened policy before opening a proof store. The second checks a faulty implementation under the unchanged trusted policy.

```bash
baseline=(--baseline-spec "$d/spec.json" --baseline-system "$d/system.json")
code=0
parallax induct "${baseline[@]}" --spec "$d/spec.json" --system "$work/weaker.json" \
  --model "$d/correct.json" --cache-dir "$work/unopened" --format json > "$work/blocked.json" || code=$?
test "$code" = 2
test ! -e "$work/unopened"
jq -e '.review.approval_retained == false and .verification == null' "$work/blocked.json"

approved=("${baseline[@]}" --spec "$d/spec.json" --system "$d/system.json" --model "$d/double.json")
code=0
parallax induct "${approved[@]}" --cache-dir "$work/store" --format json > "$work/checked.json" || code=$?
test "$code" = 1
jq -e '.review.approval_retained and .verification.report.decision == "fail"' "$work/checked.json"
parallax replay-evidence "${approved[@]}" --report "$work/checked.json" --format json |
  jq -e '.exit_code == 0 and .baseline_matches and .saved_decision == "fail" and
         .verification.model_audit.queries_replayed == 18'
```

The `reviewed_state` v1 result contains the policy review and either a complete [induction report](state-replay.md) or null when review blocks execution. The review itself may require symbolic queries. Approval retention allows verification to proceed and the ordinary induction decision then controls the exit. Both ordinary and isolated proof modes work. Rejected review returns 2 and tool errors return 3.

Use the original two pairs and model with `replay-evidence`. The `reviewed_state_replay` v1 diagnostic requires the full retained review and matching induction report. It repeats the verification queries even for cache hits. An audit cannot convert a blocked review into proof evidence. Use `review-spec --audit` on a separately saved state review to inspect a rejection. The history archive accepts standalone induction reports only. See [decision 0097](decisions/0097-reviewed-induction.md).

## Compare state policies from Git

Choose `--base` for the trusted specification and system. Choose `--candidate` for both proposed files. Use literal repository-relative paths for all four arguments. Specify new candidate paths after a rename. The optional `--repo` must name the local repository root. A saved JSON file passed to `--audit` is still read locally.

Run from the repository root with Bash, Git, the release binary and jq on PATH. The example uses one commit for both sides. Supply separate full commit IDs to compare a proposal.

```bash
set -eu
work=$(mktemp -d)
commit=$(git rev-parse HEAD)
d=examples/refunds
policy=(review-spec --repo . --base "$commit" --candidate "$commit"
        --baseline-spec "$d/spec.json" --baseline-system "$d/system.json"
        --spec "$d/spec.json" --system "$d/system.json" --format json)
parallax "${policy[@]}" > "$work/git-review.json"
jq -e --arg id "$commit" '.target == "git_state_review" and .review.approval_retained and
       .base.spec.commit == $id and .candidate.system.commit == $id and
       .base.system.sha256 == .review.before.system_sha256 and
       .candidate.spec.sha256 == .review.after.spec_sha256' "$work/git-review.json"
parallax "${policy[@]}" --audit "$work/git-review.json" |
  jq -e '.target == "git_state_review_replay" and .exit_code == 0 and
         .review.saved_exit_code == 0 and .review.review.queries_replayed == 0'
```

The `git_state_review` v1 wrapper preserves both pairs of paths, commits, blob IDs and content digests. The nested review keeps the [state policy checks](#read-both-layers). To reproduce a historical decision after a branch moves, use the original commit IDs. A different commit or path invalidates the v1 audit even if the bytes match. Read `review.saved_exit_code` only after a successful audit.

Neither command checks out files, follows symlinks or consults uncommitted replacements. Input failures can return 2 on stderr before a report exists. A Git execution failure returns 3. As with local review, no model is verified here. For a separate implementation comparison, run [committed impact](incremental-verification.md#compare-models-at-two-git-revisions) with the same selectors and trusted policy. See [decision 0103](decisions/0103-committed-state-review.md).
