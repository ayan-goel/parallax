# 0047 · Bind replay to Git commits and CI output

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#model-evidence-replay)

## Decision

A [source audit](0038-source-replay.md) can confirm compiled observations without proving which commits or policy supplied the bytes. A new comparison can choose different satisfying assignments. Comparing two fresh report files byte for byte would therefore reject valid evidence. Extend [Git revisions](0030-git-revisions.md) with an optional `--audit FILE` diagnostic.

Use the caller's selectors and original query budget. Resolve the trusted policy and base function at the base commit and the proposed function at the candidate commit. Recompute commit IDs, literal paths, blob IDs and content digests. Reject duplicate keys, extra or missing fields and unsupported versions. Check the Git decision and exit against the nested comparison and require its full [source replay](../source-replay.md). For `--ci` regenerate the complete [CI envelope](0033-ci.md) after source replay and require equality of the parsed JSON. No saved paths, replay arguments or workflow commands can select what runs.

## Compatibility and limits

Keep existing v1 verification formats and exit codes. The new `git_evidence_replay` v1 output is diagnostic only. It can confirm a saved failure. No dependencies or migration are required. Results depend on the trusted local repository and selected policy, Git, the checker, toolchain and solver. Missing original objects prevent replay. Neither check authenticates the producer or reconstructs historical timings. Changes to the CI renderer can require the original renderer for exact reproduction.

## Validation

Run `cargo test --locked -p parallax-cli --test revisions` and the [worked audit](../git-audit.md). Cover passing and failing comparisons, changed candidate policy, a rename, dirty files, different commits containing identical blobs, altered budgets and source evidence, missing Git or report files, duplicate keys, and tampering with each CI output.
