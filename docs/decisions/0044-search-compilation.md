# 0044 · Prepare one interpreter per bounded search

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#5d--bounded-histories)

[Decision 0077](0077-search-prefixes.md) supersedes the choice to recompute every transition of a shared prefix.

## Decision

[Decision 0022](0022-bounded-search.md) chose repeated trace compilation to keep one implementation of the state machine. For a successful four-choice search through depth four this compiled the transition and invariant programs 342 times each, counting the alphabet validation run. The programs, reset values and event declarations are identical for every word.

Share a private preparation step between [trace](../../crates/parallax-engine/src/trace.rs) and [search](../../crates/parallax-engine/src/trace/search.rs). Parse and compile the original model and invariant, compute the reset and check each event against the input types. The search compiles each program once, even if a reachable failure will end enumeration early. This replaces only the repeated preparation choice in decision 0022. The full alphabet receives the same field and value checks before enumeration. It no longer runs as an additional hypothetical history.

Start each word from a fresh copy of the checked reset. Replay its event indices in order. Recompute every successor, invariant and business observation through the same interpreter as a standalone trace. Serialize the original field strings to compact JSON, including any leading zeroes. Recheck byte and observation bounds for each generated history, which can exceed the alphabet's size. Do not reuse a previous word's final state or search frontier.

## Tradeoffs and compatibility

A separate fast interpreter could drift from the trace semantics. Prefix caching would retain more states and require explicit rules for undefined values and competing failure paths. Keeping a single preparation alive for one invocation avoids both costs. Search still retains the current word and its trace. Runtime grows with the number and lengths of the enumerated words.

No model, API, CLI, dependencies, report versions, exit codes or limits change. Search remains a bounded diagnostic without release authority. Exhaustion cannot establish induction.

## Validation

Follow the [cost comparison](../state-search-cost.md). Require identical complete reports for both failures and unresolved cases. The [differential tests](../../crates/parallax-engine/tests/search_equivalence.rs) also generate words independently and compare the first stopping trace with a newly compiled interpreter. Keep the original alphabet validation, priority and bound tests.
