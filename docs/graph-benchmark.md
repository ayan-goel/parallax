# Measuring concrete prerequisites and caller reuse

The [typed graph verifier](decisions/0023-call-graphs.md) checks every implementation and every concrete call site before it may reuse a caller proof. The [Linux driver](../tools/graph_benchmark.py) counts the solver queries in each of these three groups separately. This measures different work from the [4,096-node model benchmark](cache-benchmark.md).

## Reproduce the checks

Use Linux, Python 3.9 or later, the [development toolchain](development.md) and Z3 on PATH. The script imports the existing [finance driver's](../tools/benchmark_finance.py) standard library timing and JSON helpers. It uses no credentials. From the repository root, build once and leave the executable and solver unchanged throughout the sweep.

```sh
cargo build --locked --release --workspace
python3 -B tools/graph_benchmark.py --sites 4 > target/graph-smoke.jsonl
python3 -B tools/graph_benchmark.py > target/graph-results.jsonl
```

The full sweep uses 4, 8 and 16 sites. Select one size with `--sites`. The defaults are one repetition and 5,000 ms per solver query. Use `--repetitions` for independent stores and `--timeout-ms` to set a different query budget. Keep failures and incomplete runs in the sample. An optional stress check with `--sites 4 --timeout-ms 1` can produce matching unknowns. These must still fail validation.

## Workload and expected behavior

Version 1 pins the reviewed [synthetic payment diamond](../examples/graph/payment.json). Insert zero, four or twelve additional calls to the same idempotent cap before the original cap. All sites reach the caller. The two shares still split the capped payment and the sum still recovers it. The same contract ID can occur at many sites, so each outcome identifies its site, stage and requirement.

Start each size and repetition with a new private proof store. Each case changes the original graph independently. Run the ordinary command and then the same command with `--fresh` on identical bytes and the same store. The forced run also reads and writes the store. Cases retain store contents in this fixed order.

| Case | Change | Expected ordinary caller result |
| --- | --- | --- |
| cold | Original graph | Two new proofs |
| warm | Same bytes | Both proofs reused |
| rewrite | Add zero to every CAP implementation result | Both proofs reused only after fresh checks |
| rewire | Reverse the ordered arguments of the sum | Both proofs recomputed because the assumptions changed |
| broken | Always pay the merchant zero | Refute the merchant implementation and block both caller claims |

For N sites, every complete invocation checks N implementations and N preconditions, with two queries per check. The caller adds four queries when checked afresh and zero when both proofs are reused or blocked. Every invocation accounts for 2N + 2 outcomes including blocked claims. Summing the number of unique ancestors at each site gives 5, 27 and 119 respectively. These counts describe transitive dependencies, independent of the time spent verifying them.

A valid default sweep has 15 pairs, 30 invocations, 620 claim observations, 12 eligible hits, six refutations and twelve explicit blocked results. The expected query totals are 560 implementation, 560 precondition and 72 caller queries. These are accounting checks on the workload. They give no estimate of latency improvement from a different policy.

## Read the JSON lines

- `environment` records binary and fixture digests, platform, Python version, CPU affinity count, sizes, case order and options. Generation is deterministic and uses no random seed.
- `pair` compares decision, exit, every expected outcome, missing IDs, caller proof keys, joint contract identity and tool versions. Each side records issues, outcome reasons, expected and actual hits, and stage totals. A missing outcome becomes `not_run` and its ID is listed in `missing`. Explicitly blocked IDs are separate from missing results.
- `queries` and `query_ms` count only queries executed in this invocation. The latter sums the verifier's integer millisecond timings. Reused entries retain historical query records in the raw report. The driver excludes those records. Stage totals omit other costs such as building and serializing the lowered models.
- `timing` includes every attempt for a size, case and mode. It reports median and nearest-rank p95 wall time and maximum Linux `wait4` RSS in KiB. The wall interval includes launch, solver work, store access and report output through process exit. It excludes input generation and Python parsing. RSS is a high-water mark for the single invocation including waited-for children where applicable, without summing concurrent memory use. One observation cannot characterize tail latency. Record machine load, CPU and quotas for controlled experiments.
- `summary` counts disagreeing pairs, unexpected invocations, missing IDs, outcomes, hits and queries. Exit 0 requires complete agreement and all expected behavior, including blocked calls. Exit 2 indicates unmet expectations such as matching unknowns. Exit 3 covers pair disagreements, unexpected process exits or a changed executable. An interrupted or malformed run without a successful summary is unusable.

Both modes share the same implementation and solver. This diagnostic does not authorize skipping any prerequisite, changing release policy or accepting a deployment. See [decision 0040](decisions/0040-graph-benchmark.md).
