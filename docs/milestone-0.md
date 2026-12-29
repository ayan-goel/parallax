# Milestone 0 · Financial workspace

The finance project starts at version 0.1.0. The prior verifier, provider code, service, corpus, benchmark scripts, submodule, examples, workflows and handbook were removed. The old CLI and artifact schemas have no compatibility layer. For historical inspection use revision `40e5f19` in a separate checkout. Historical evidence cannot establish financial claims.

## Verification

The three packages compile with the pinned toolchain. The [policy suite](../crates/diffstone-engine/src/policy/tests.rs) checks each mixed case in both orders where applicable.

| Evidence | Decision |
| --- | --- |
| All approved required IDs proven | Pass, 0 |
| Approved required violation and another proof or timeout | Fail, 1 |
| Empty, advisory only, draft, missing, bounded or unknown | Incomplete, 2 |
| Infrastructure failure or contradictory evidence, even alongside a violation | Error, 3 |

A second proof for A cannot fill a missing B. A valid proof of A can resolve a prior inconclusive attempt at A. The policy consumes already grouped evidence. The caller must enforce identity and preserve the full report.
