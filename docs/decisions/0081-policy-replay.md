# 0081 · Replay changes to a reviewed policy

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#approval)

## Context and decision

[Reviewed verification replay](0053-reviewed-replay.md) handles retained approvals with completed verification. A rejected change has no resulting proof to audit. The review can nevertheless contain a useful witness of lost coverage or a weaker assertion. Comparing output bytes from a second run would reject different valid witnesses or query timings.

Add [offline audit](../policy-replay.md) to both [local](0013-review.md) and [committed](0072-git-policy.md) specification review. Rebuild ordered claims, changes, approval retention, output validity variables and exact solver questions from caller-selected bytes. Require the same timeout. Each changed semantic claim must carry three conclusive checks. Verify every saved witness using the two interpreters on the same symbolic assignment. Reject altered fields, duplicate keys, missing checks or an unresolved domain before invoking Z3. Require a nonempty proposed required set. Pure structural comparisons need no solver.

Issue only the regenerated queries under the matching solver version. A fresh satisfying assignment may differ. A concrete witness against a saved absence is a contradiction, including a newly demonstrated undefined guard. An unknown answer remains unresolved. In Git mode bind the entire review wrapper to the same commits, paths, blob IDs and digests before crediting the nested audit.

## Compatibility and validation

New `spec_review_replay` and `git_spec_review_replay` v1 diagnostics. Preserve original commands, formats and exit meanings without the audit flag. Use the same 1 MiB input and 16 MiB report limits. A confirmed rejection remains a rejection. Timing, actual historical execution, signer identity, implementation reachability and independent proof certificates are outside replay. No migration or dependency changes.

Run the guide and `cargo test --locked -p parallax-cli --test policy_audit --test revisions --test review --test reviewed_replay --test draft_comparison` plus `cargo test --locked -p parallax-engine --test review`. Check alternate valid assignments, tampered arbitrary observations including undefined values, changed approval, forged solver absence, missing tools, moved refs with identical policy bytes, altered metadata and no-query review.
