# 0051 · Profile memory across a verifier process tree

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#local-proof-store-coordination)

## Decision

The original [impact driver](../../tools/benchmark_impact.py) compares two complete diagnostics. Its `wait4` high-water value can miss the memory needed for a verifier and solver resident together. Adding individual high-water marks would combine peaks from different times. Two invocations also provide little information about latency variation.

Add an opt-in [profile v1](../cache-benchmark.md#process-tree-memory-and-tail-latency) with repeated rounds. Reuse the original command generator, fresh comparisons and case checks. Hold model shape, semantics, evidence and query counts fixed. Compare the complete ordered explanations, including paths, across repetitions. Retain the raw invocation metrics and group nearest-rank p95 by shape and edit. A partial or inconsistent sweep cannot be used as a complete result.

Sample parent relationships and resident pages from Linux `/proc/<pid>/stat`. Some workers lack the per-thread `children` interface. Capture the existing PIDs before CLI launch and avoid opening their records during sampling. Drop an excluded PID after observing it absent. Follow the process tree from the CLI in each scan. Use a pidfd to wake promptly on CLI exit between scans. The standard library suffices. This design needs no privileged cgroup creation or external tracing daemon.

A resident sum counts shared pages in each process. A non-atomic scan can miss short peaks or overlapping lifetimes, and scheduling delays can expand the requested interval. The driver reports actual sample gaps and its own sampling CPU time. Include the cost of sampling in comparisons and keep the sampling interval fixed. The original driver keeps its output format and performs no sampling. Existing measurements need no migration. This adds no solver parallelism, memory budget or release authority.

## Validation

Run `python3 -B tools/test_profile_impact.py` for synthetic process ancestry, a live three-generation tree, percentile rank and rejection of invalid runs. Follow the [worked sweep](../cache-benchmark.md#process-tree-memory-and-tail-latency) for the full 4,096-node workload. Require stable explanations, correct outcomes including the expected refutation, six fresh queries per side and at least one observed descendant per invocation. Compare the original driver's output with a baseline excluding timing and memory.
