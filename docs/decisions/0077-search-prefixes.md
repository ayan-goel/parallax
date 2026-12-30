# 0077 · Retain the exact common prefix of adjacent histories

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#5d--bounded-histories)

## Context and decision

[Shared preparation](0044-search-compilation.md) compiles once. It still simulates every event of every word from reset, even when the next word changes only the final event. A full search over four choices through depth five considers 1,365 histories and 6,372 event positions.

Keep the previous fully successful trace inside a single prepared search. Determine the longest common prefix by literal alphabet positions. Discard every later step and restore state exclusively from the last retained successor, or reset when there is no common prefix. Restore constant inputs from the same preparation. Every appended step reads all event fields from its own selected assignment. Preserve the first failure or incomplete result in the existing order. Stop immediately on either. No failed or partial history can become a prefix for another word.

At equal positions, fixed inputs and deterministic transition semantics give identical state and observations by induction on the prefix. No equivalence between different choices is assumed. Prevalidation still covers all event assignments. Calculate the byte limit, observation limit, digest and requested length from the complete word. Number suffix steps after the retained ones. Never reuse beyond this invocation.

## Alternatives and compatibility

A queue of all prefixes or a state map would require more memory and a policy for merging distinct histories. Retaining only the immediately preceding trace bounds stored evaluations by the current depth limit and preserves original event strings, including leading zeroes. Reconstructing the last successor has a cost, especially for short words. A full four-choice search through depth five needs 1,812 new transition evaluations under this enumeration, excluding preparation. No change to solver use, bounds, version 1 trace and search reports, counts, release decisions or CLI options.

## Validation

Run `cargo test --locked -p parallax-engine --lib trace::search` and `cargo test --locked -p parallax-engine --test search --test trace --test search_equivalence --test provider_gap`. Compare complete reports with independently compiled traces on duplicate choices, a late failure, undefined successor and oversized generated histories. Use the [paired measurements](../state-search-cost.md#adjacent-history-prefixes) for release comparison, including the unchanged six-case workload and three opt-in crash cases.
