# 0088 · Replay the complete Rust graph source selection

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#multiple-call-dependency-discovery)

## Context and decision

Individual graph and helper replays cannot detect a dropped source, a reassigned helper or altered caller metadata in a [combined check](0087-graph-sources.md). A byte comparison with another live run would also reject alternative valid solver samples and timing changes.

[Replay the combined diagnostic](../graph-sources.md#replay-the-entire-selection) from the caller's graph and exact source selections. Compare the full local caller inspection, per-contract coverage, hashes, budget and summary. Reject conflicting saved results and cache-based substitutions. Require [fresh graph replay](../graph-replay.md) with refinement enabled, followed by [independent helper replay](0085-helper-replay.md) in contract ID order. Publish the reconstructed original exit code only after all checks succeed.

## Tradeoffs and migration

Keep the existing v1 source report and introduce a separate v1 replay diagnostic. The 16 MiB limit applies to the entire input. A complete graph and all helper checks incur the original solver and compilation costs again. Stop at the first failed audit rather than produce an apparently complete record for independent stages. No new dependency or release decision. A successful audit cannot establish repository ownership or crate linking.

## Validation

Run the guide and `cargo test --locked -p parallax-cli --test graph_sources --test helper`. Check a clean result, a caller mismatch, a compiled source discrepancy and substitutions of fields, files, site inventories, compiled samples and nested checks. Distinguish unavailable tools from invalid evidence and reject duplicated keys.

[Decision 0089](0089-committed-graph-sources.md) adds committed input selection and a v2 replay with Git identities.
