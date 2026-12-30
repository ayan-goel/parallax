# 0093 · Compare one observed history under two models

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#5-roadmap)

## Context and decision

A [stateful repair](0091-state-strategy.md) checks original counterexample assignments. An inductive witness need not be reachable. The [receipt example](0090-receipt-retirement.md) also shows that the first state error and its financial effect can occur at different events.

[Replay one full log](../trace-comparison.md) on both models. Share the original specification, system, constants and event sequence. Reset models separately and feed each its own successor state. Identify the first changed value separately for each output. Preserve both traces, even when they fail at different positions. Never substitute state or synthesize observations beyond a stopped trace.

## Tradeoffs and compatibility

Two complete traces can double the retained observations. Keep per-trace limits unchanged. A later unresolved step blocks classification of either history as an improvement. Report observed failures even for draft requirements. No aggregate monetary assumption enters the engine. Keep normal trace and reduction modes unchanged. The new v1 comparison requires no solver, new dependencies or release permission.

## Validation

Run the worked example and `cargo test --locked -p parallax-engine --test trace_comparison --test trace_reduction --test trace` and `cargo test --locked -p parallax-cli --test trace_comparison --test state`. Compare each nested record against a standalone run. Exercise reset-only differences, later output changes, two failing models, a new failure on a second history, stopped suffixes, unresolved guards and malformed replacements.
