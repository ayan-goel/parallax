# 0030 · Verify a restricted Rust pair from Git objects

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

[Decision 0072](0072-git-policy.md) supports separate policy review between committed manifests.

## Decision

Extend [restricted source comparison](0015-restricted-rust.md) with [a local Git input adapter](../revisions.md). A review needs the exact approved policy and both implementations even if the working tree contains other changes. Resolve the requested commits and select explicit paths from their trees. Read the policy only from the trusted base. A new JSON wrapper records the three input identities and the complete source report. Preserve the original source release policy and every nested outcome.

Use the local Git executable through bounded Tokio subprocesses. This avoids adding a Git library or creating worktrees. Require a repository root and select exact refs with `show-ref --verify` before peeling to commits. Git's revision parser alone can resolve a missing fully qualified name to a different branch bearing that prefix. Disable replace objects and use literal pathspecs. Check the returned path, type and mode with `ls-tree -z` before reading raw bytes using `cat-file blob`. No checkout, smudge, text conversion or candidate build scripts are needed. No rename heuristic can silently change the selected path.

## Trust, limits and migration

Trust the caller's selection of base and paths, local Git binary and repository metadata, compiler and solver. Select a protected commit ID for the policy. Git hashes identify content but cannot authenticate the reviewer. Local object availability is required. Suppress inherited Git settings, optional locks, prompting, lazy fetching and transport protocols. Ten seconds per Git operation bounds local metadata and object reads independently of solving. Cap blob reads at the existing 1 MiB CLI limit and bound metadata reads by the expected response. Return incomplete on unresolved input and an execution error on tool failure.

This adds a command without changing previous inputs, outputs or cache keys. Reuse the existing allowlist parser, fresh solver and temporary compiled replay harness. The command cannot discover impacted functions or verify an arbitrary Rust crate. Source proof reuse remains outside this change.

## Validation

Run `cargo test --locked -p parallax-cli --test revisions`. The [disposable repository tests](../../crates/parallax-cli/tests/revisions.rs) compare outcomes and digests with direct comparisons on unchanged, correct, equivalent and faulty functions. They cover explicit renames, changed policy, a dirty index, uncommitted and untracked files, replacement refs, missing and ambiguous refs, invalid paths, absent Git and, on Unix, links and oversize blobs.
