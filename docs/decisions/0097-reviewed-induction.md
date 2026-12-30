# 0097 · Require a retained baseline before induction

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#4-evidence-and-release-policy)

## Context and decision

A standalone [policy review](0096-state-review.md) can be omitted or applied to different files by mistake. Add an optional paired baseline to [induction](../state-review.md#require-the-review-before-induction). Read the proposed bytes once. Retain the full review. Only a retained approval permits checking the model or looking up [stored proofs](0095-state-cache.md). A changed invariant can trigger symbolic comparison, but it cannot trigger model verification.

Rebuild the exact successful policy review before auditing the nested induction. Require the wrapper exit to agree with the nested exit. Verify every original and generated claim without a store. Preserve the historical model decision separately from the audit exit.

## Tradeoffs and migration

Require both baseline files. Without them keep existing standalone results. The v1 reviewed wrapper can carry a v1 or v2 induction. This local gate assumes a trusted baseline and authentic file selection. It does not validate signatures or change history formats. An unretained review has no verification to audit. No new dependency.

## Validation

Run the guide and `cargo test --locked -p parallax-cli --test reviewed_induction --test state_review --test reviewed_replay --test induction_replay --test induction_cache`. Check a retained failure, cold and warm stores, missing options, removed refund protection, weakened invariant, missing solver, blocked store access, changed baseline bytes, forged review and missing model witness.
