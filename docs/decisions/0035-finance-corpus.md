# 0035 · Freeze a synthetic financial evaluation

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#financial-evaluation)

[Decision 0080](0080-finance-reachability.md) adds a separate v2 selection with observed state histories.

Timing only successful checks conceals dropped obligations and stale evidence. Pin the [case inventory](../../tools/finance-v1.json), fixture identities, ordering seed and deliberate mutations. Keep the larger [shared reservations](0031-reservations.md) suite separate from default regression runs. The public holdout tests a separate workload. It cannot measure generalization to unseen inputs.

Use a [Linux driver](../../tools/benchmark_finance.py) and the release CLI with Z3. Record process time, peak RSS, unknowns, missing IDs, witnesses, versions, denominators and query counts. Compare ordinary fee runs against forced fresh runs. No agent requests, application changes or new dependencies. Freeze a new version for changes to case counts or expectations. Require zero incorrectly accepted faults, missing claims and fresh disagreements.

Follow the [evaluation guide](../financial-evaluation.md) for the default and expanded runs. A one-millisecond query budget should retain incomplete attempts and exit 2. Timing samples describe this machine only. Neither benchmark completion nor a model proof authenticates production behavior.
