# 0055 · Measure competing publications at both capacity limits

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#local-proof-store-coordination)

[Store coordination](0026-store-coordination.md) serializes publication, but does not serialize complete runs. Testing writers in an empty store misses the interaction between replacement, eviction and [conflict markers](0046-cold-conflicts.md). Comparing only total size would also miss eviction of the wrong key.

Test both production limits with Linux subprocesses. Keep one worker holding a previously read entry while two processes insert distinct keys and another replaces an entry. Check exact victims and survivor contents. Quarantine one evicted key and verify the stale publisher cannot recreate it. Keep earlier markers intact.

Complement the process tests with a [release benchmark](../cache-benchmark.md#competing-publications) using sparse private placeholders instead of thousands of unrelated solver calls. Measure logical capacity, separate serial and concurrent launches, compare each outcome with isolated fresh checks and trace each reused proof to the exact writer inputs and queries. The last publisher can differ by key. Query duration fields can change byte lengths. Check sizes within each run and compare victims across schedules.

No production behavior changes, new dependencies or migration. A matching digest is insufficient to authenticate a different store. No evidence moves between stores. Run `cargo test --locked -p parallax-engine --lib store::`, `python3 -B -m unittest discover -s tools` and the benchmark. Inject stale origins and incorrect victims in the benchmark tests.
