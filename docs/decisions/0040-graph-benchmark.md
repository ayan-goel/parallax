# 0040 · Measure prerequisite work in typed call graphs

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#4c--incremental-graph-verification)

[Decision 0065](0065-shared-callees.md) adds a separate opt-in mode for identical implementation proofs within one graph.

The [graph checker](0023-call-graphs.md) verifies callees and call sites independently of downstream cache hits. Counting caller hits alone cannot explain the cost of checking the graph. The large model benchmark measures expression dependencies within a model. It cannot isolate these concrete precondition checks.

Use a [versioned Linux benchmark](../graph-benchmark.md) over the existing split payment and chains of repeated caps. Keep the reviewed contracts and requirements unchanged. Vary the number of predecessors through the current sixteen-site limit. Compare each ordinary run against forced fresh evidence. Count actual query time separately from historical query records on hits. Retain refutations, blocked claims, timeouts, absent outcomes and pair disagreements. Include a broken helper so a cache hit can never conceal a required failure in a successful benchmark.

Use the release CLI and existing JSON reports to avoid instrumentation changes. This limits stage attribution to reported query timings. Measure whole-process latency separately. The synthetic workload cannot establish general speedups or justify skipping prerequisites. No CLI, schema, dependency or release policy changes. A change to cases, fixture or denominators requires a new benchmark version.

Run the [smoke check and full sweep](../graph-benchmark.md#reproduce-the-checks). Require every paired outcome and proof key to agree, all expected hits and misses, fresh prerequisite accounting and explicit blocked IDs. A pair of matching timeouts cannot count as success.
