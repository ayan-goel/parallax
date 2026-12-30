# 0114 · Bind fallible method comparisons to Git objects

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and decision

A proposed revision can change its own requirements or move a file. To compare [fallible methods](0113-fallible-rust.md), share the [existing Git resolver](0030-git-revisions.md) and select this grammar explicitly with `revisions --fallible`. Resolve both selectors once. Read the policy and before image from the base and only the after image from the proposal.

Use distinct version 1 envelopes for verification and replay. Require the outer exit to match the nested result and reconstruct the full committed selection before running the source audit. Preserve the original exit within that audit. A copied local report by itself lacks committed provenance. Matching bytes at a different path or commit cannot stand in for the selected objects.

## Tradeoffs and migration

No checkout, external fetch, new dependency or migration. Preserve ordinary revisions and reject mixing this diagnostic with `--ci`. That renderer expects one scalar output per side and cannot describe a result tag separately. Both new envelopes are diagnostic only and use the existing escaped JSON writer.

## Validation

Run `cargo test --locked -p parallax-cli --test revisions --test fallible` and [the committed example](../fallible-rust.md#compare-commits-under-the-base-policy). Check passing and failing candidates, a rename, dirty checkout, edited candidate policy, moved ref, duplicate bytes under a different path, altered outcome, missing blob and unavailable Git. Retain the six replay queries and the native result tags.
