# 0078 · Reproduce a failing transition with fewer observed events

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#5d--bounded-histories)

## Context and decision

[Search](0022-bounded-search.md) enumerates event choices and can hit a different failure before reaching the one in an incident report. Dropping one event at a time can miss a removable cycle of several events. A failing trace already supplies an ordered sequence of observed states. Use those states to shorten the first failure without changing what each retained transition sees.

Run the full [trace](0017-induction.md) first. Reject reduction on any unresolved required guard, undefined invariant or stopped successor, including in the suffix. Keep the complete original. A false reset needs an empty history. Otherwise take the first step with a required violation or false invariant. Process earlier transitions in order, retaining a shortest path from reset to each observed state. Initialize reset with the empty path. For each edge, append its original index to the best path to its pre-state. Replace the destination path only if strictly shorter. Append the original failure to the best path to its pre-state.

By induction after processing each edge the stored paths are shortest among ordered subsequences of those edges preserving their original endpoints. A longer path to the same state cannot enable a different subsequent transition. State equality uses all canonical typed state values in declared order. Constants are fixed. Event positions preserve original values, including leading zeroes. Reparse and rerun the selected history from reset. Check every retained evaluation and post-invariant, ignoring only the renumbered event index.

## Tradeoffs and compatibility

Add [`trace --reduce`](../trace-reduction.md) and diagnostic JSON v1 without changing ordinary trace output. Retain at most 257 states and a bounded list of event indices per state. Path copies can cost quadratic space in event count under the 256-event limit. Full output can be larger than an ordinary trace. No inference about omitted external side effects, global minimality, future events or release approval. No change to solver usage, language, search limits or dependencies.

## Validation

Run the example and `cargo test --locked -p parallax-engine --test trace_reduction --test trace --test search_equivalence` and `cargo test --locked -p parallax-cli --test trace_reduction --test state --test search`. Compare against all 256 prefix subsets of a small failure. Exercise false reset, invariant-only failure, undefined suffix, unknown values, both sides of a crash, a delayed duplicate after completion, exact input spelling and a padded 256-event history.
