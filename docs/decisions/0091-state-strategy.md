# 0091 · Include induction in local strategy checks

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#4-evidence-and-release-policy)

## Context and decision

A repair can fix the selected business example while leaving an invalid reset or transition. Asking reviewers to manually reproduce the two generated claims invites mismatched state partitions or assumptions. Use the same typed expansion as `induct` before a [strategy check](../strategy.md#include-state-invariants-in-a-proposed-edit-or-split). Freeze the resulting manifest and leave the one-binding limit, witness replay and case coverage rules unchanged.

Use the exact original specification, system and expanded manifest digests. Two files can have the same normalized expansion while differing in their original bytes. [Replay](0070-strategy-replay.md) checks all three identities and then audits the complete original and regenerated follow-up evidence.

## Tradeoffs and compatibility

The optional system selects v2 for the outer diagnostic and replay only. Nested model reports stay fresh v1. Require all ordinary input and query limits and a generated manifest of at most 1 MiB. Omitting the system preserves the original interface. This adds solver work and no new dependencies. An induction witness alone cannot establish reachability. No change to release authority.

## Validation

Run the guide and `cargo test --locked -p parallax-cli --test state_strategy --test strategy_audit --test induction_replay`. Check a successful repair, a one-binding edit that still violates induction, an open/closed split of IND-STEP, a draft invariant, a changed input with identical meaning, altered identities and missing system selection on replay.
