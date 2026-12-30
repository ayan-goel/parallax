# 0065 · Share a passing implementation proof within one graph

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#4c--incremental-graph-verification)

## Context

The [prerequisite benchmark](0040-graph-benchmark.md) invokes the same cap implementation at thirteen sites in a sixteen-site graph. On the shared Linux worker, three repetitions of the original benchmark produced 45 pairs with no disagreements. The 16-site runs took a median 1,274 ms, including a median 557 ms of implementation queries. The four-site control has no repeated implementation. This workload justifies testing a narrower alternative to caching concrete predecessors across revisions.

## Decision

Add opt-in `graph --share-callees`. Keep the [ordinary graph check](0023-call-graphs.md) and discovery commands unchanged. In deterministic dependency order, issue a fresh implementation proof for each distinct pair of generated specification and implementation byte strings. The generated specification contains the contract ID, revision, approval, scope, typed domain, result, guard, definedness check and assertion. The verifier has validated the entire typed graph first. Preserve the same query budget and trusted solver throughout an invocation. Only a passing result can become an origin. A failed, unresolved or unapproved implementation must be checked again at each use.

A callee proof quantifies over its own formal arguments. The actuals at two sites can differ, even when the implementation is identical. Check every concrete precondition afresh, including all its transitive predecessors. Retain all blocked claims, refinement rules and abstract caller cache keys. Never transfer an implementation proof to a later graph. Reject combining sharing with forced fresh verification.

## Evidence and migration

Opting in emits `call_graph` v2. Keep the complete model report on each site, including the original assignment and query timings. Add one top-level `callee_origins` object mapping each copy's site name to the earliest passing site that produced its proof. Original sites are absent from this map. Use an empty object if there are no copies. This costs report space but keeps each nested result inspectable in isolation. Count implementation queries only at original sites. Validate the map before relying on those counts.

Use `replay-evidence --graph FILE --share-callees` for v2. Reconstruct origins in the original dependency order. Require equality of the parsed reports on a copy and its origin. Run [full replay](0042-graph-replay.md) independently at every site, including copies. A map alone never validates a proof. Replay cannot authenticate historical execution counts or elapsed times.

The original flags still produce and audit v1. The Rust `check` and `audit` signatures stay unchanged. Use `check_shared` and `audit_shared` for v2. Rust callers constructing a GraphReport literal must initialize the new optional field. No new dependency or file migration. Proof sharing assumes a stable trusted verifier and solver during each invocation, just as for the graph itself.

## Validation

Run `cargo test --locked -p parallax-cli --test shared_callees --test graph_replay --test graph --test discover` and `cargo test --locked -p parallax-engine --test graph --test graph_cache --test graph_evidence --test graph_refinement`. Compare fresh and shared failures, blocked callers and refinement. Count independent real Z3 launches and reject changed origins and altered copies. Run [the paired measurement](../graph-benchmark.md#within-run-implementation-sharing) to check savings and agreement. The initial 60 comparisons agreed and showed lower median latency for both repeated-helper workloads.
