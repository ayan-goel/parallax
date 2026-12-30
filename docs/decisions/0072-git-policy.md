# 0072 · Review requirement edits between exact commits

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#approval)

[Decision 0081](0081-policy-replay.md) adds an audit of saved policy comparisons and symbolic witnesses.

## Context and decision

[Git source checks](0030-git-revisions.md) use the trusted base policy. They cannot tell a reviewer whether a proposed policy would have hidden the same failure. Extracting the proposal into a checkout risks inspecting a different edit, particularly after a rename or a staged change.

Extend [specification review](0013-review.md) with two explicit Git selectors. Read `--baseline-spec` at the trusted base and `--spec` at the candidate. Permit independent literal paths to accommodate renames. Resolve identical selectors once. Use the existing bounded Git object reader. Preserve both identities, the complete structural and symbolic review, and every unresolved check. Reuse the CI JSON escaping for runner delimiters. Text summaries include the resolved commit IDs and escaped paths.

Keep code verification independent so a proposed policy cannot supply release authority or suppress a violation. Require two invocations pinned to identical commit IDs to review code and policy together. A moving ref can otherwise resolve differently across invocations. The caller must choose the authoritative path and base revision. Labels and hashes cannot establish trust.

## Compatibility and validation

Use `git_spec_review` v1 only for Git inputs. Keep existing local files, text and JSON output, timeouts, review semantics and exit codes unchanged. No new dependencies, external requests or extra compilation. Invalid or missing selections leave review incomplete. Reject a lone selector or `--repo` without both revisions before reading local files.

Run the [policy example](../revisions.md#review-committed-requirements-separately) and `cargo test --locked -p parallax-cli --test revisions --test review --test reviewed_replay`. Check a renamed manifest, absent path despite a working copy, dirty index, replace refs, a proposal excluding equality, added and deleted claims, runner text and unavailable Git. Require the separate source check to refute the threshold implementation under exactly the base identity used in review.
