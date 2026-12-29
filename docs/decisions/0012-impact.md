# 0012 · Predict invalidation alongside two fresh runs

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#5-roadmap)

An edit can affect a proof even when the result stays the same. Use `parallax impact` to compare two fully validated models. Walk named references in separate input, definition, model and requirement namespaces. Follow both branches conservatively. Distinguish feasibility dependencies from the larger violation query. Explain a changed fact with a shortest path. Preserve candidate manifest order and report removed IDs separately.

Compiler indices depend on compilation order. Matching IDs or shared query suffixes would miss changes. The extra graph traversal and two complete runs cost time, but predictions cannot determine release success. Count actual attempted solver queries separately from version probes. A zero budget launches no query.

Diagnostic JSON v1 includes the original v1 reports, named facts and per-claim predictions. No migration is necessary. Exit 0 means the comparison completed even if one model fails. Exit 2 covers incomplete comparisons and malformed manifests. Exit 3 signals infrastructure failure or a definitive contradiction. Keep `verify` as the release gate.

Validate with the [fee comparison and mutations](../incremental-verification.md), including malformed unused bindings, namespace collisions, tool failures and zero budgets. The model-only reports and solver replay must still pass the existing suite.
