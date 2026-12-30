# 0070 · Replay model advice, case splits and repairs

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#agent-workflow)

[Decision 0071](0071-repair-consistency.md) checks every replacement proof on the original counterexamples.

## Context and decision

A [model audit](0025-evidence-replay.md) cannot establish that a generated case uses the requested assertion or that the recorded diagnosis follows from the edited computation. Repeating a live advice request could select another strategy. A fresh solver run could return another valid witness.

Add [offline audit](../strategy.md#audit-a-saved-strategy) to the existing checks and model advisor. Require the caller's original files and budget. For advice require a separate recorded response, the same approved required target and a valid suggestion for the recorded outcome. Check the outer fields, the complete suggestion and equality between the two copies of the original report. Never use an embedded plan or replacement as the source of the second check. Do not start a provider.

Replay both model reports as fresh v1 evidence with one solver version. For a split, rebuild the coverage and case obligations from the supplied plan and original manifest. For a repair, require the same specification, compare typed bindings and recompute the entire diagnosis from the original verified assignment, including dependencies and replacement observations. Reapply the same strategy policy to the audited decisions and ordered outcomes. Match the entire wrapper including saved exit and diagnostic. Reject duplicate keys and missing fields.

## Tradeoffs and compatibility

Keep the [original strategy](0027-agent-workflow.md) and provider output formats. Add `strategy_replay` and `model_advice_replay` v1. Use `--audit FILE` alongside the selected inputs. Complete failures remain visible on a successful audit. Incomplete proofs do not qualify even if the follow-up succeeded. An unknown target that was eligible for live splitting has no conclusive original evidence to audit.

Standalone plan and model digests bind exact bytes. A recorded suggestion is compared by typed content, including hints. Its raw digest is separate. Nested report hashes refer to compact reserialization. Preserve the existing 16 MiB report limit, 1 MiB model and specification limits and 64 KiB recording limit. Expansion can make a near-limit split too large for replay. No new dependency or migration. Rechecking both reports costs solver time. No provider attribution, independent proof certificate, approval or release authority follows.

## Validation

Run the release walkthrough and `cargo test --locked -p parallax-cli --test strategy_audit --test agents --test session --test model_advice_transport`. Check changed wrapper outcomes, altered cases, malformed queries, hints, unapproved targets, substituted attempts, missing diagnoses, remaining violations and coverage holes. Require rejection of incomplete proofs, incompatible modes, wrong budgets and missing tools. Run the engine strategy tests and agent crate separately.

[Decision 0099](0099-split-consistency.md) adds a consistency check between the original and generated split samples.
