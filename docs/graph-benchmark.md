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

## Within-run implementation sharing

This separate experiment uses the same sizes and five edits. Each comparison runs ordinary v1 with the caller cache, v2 with [implementation sharing](decisions/0065-shared-callees.md) and the caller cache, and forced fresh v1. Use Linux with the same development prerequisites. Keep the machine free of unrelated builds during timing.

```bash
cargo build --locked --release --workspace
python3 -B -m unittest discover -s tools -p test_graph_sharing.py
python3 -B tools/graph_sharing.py --repetitions 4 > target/graph-sharing.jsonl
```

Each mode uses a separate new store per size and repetition. Ordinary and shared trade the first position on alternating repetitions. The forced run always follows them. Compare the ordinary and shared wall times to isolate the effect of sharing. The forced run establishes the reference results. Vary one size with `--sites 8`. A stress run with `--timeout-ms 1` must fail validation even if all modes agree on unknown outcomes.

The program checks the v2 origin map against the generated CAP chain, down to the name of its first site. Every copied implementation must equal that site's passing evidence. Count its original solver calls only once. Preserve all individual outcomes in each of the three reports, including failures and blocked caller claims. Compare all outcomes, decision, proof keys, graph and contract digests, versions and query counts against the reference or expected workload. The benchmark trusts the local executable. A separate Unix integration test counts actual Z3 subprocess launches on a five-site graph.

The default sweep has 60 comparisons and 180 invocations. Expect 560 concrete sites per mode, each requiring two precondition queries. With four distinct helper implementations per graph, the shared run should use 480 implementation queries against 1,120 without sharing. Caller cache hits are independent of this change. Each timing row groups all five edits within one size and mode. It reports median, nearest-rank p95 and the largest Linux wait4 RSS observation. At four repetitions each row contains 20 samples. The mixed workload, synthetic repeated cap and shared host limit generalization. Keep the original v1 benchmark and its denominators separate.

### Cloud comparison on 2026-12-30

The default four repetitions ran on shared Linux x86-64 with a Xeon Platinum 8559C, four CPUs in the affinity mask, Rust 1.88.0, Python 3.12.3, Z3 4.15.4 and 5,000 ms per query. Release binary SHA-256 was `9f04dcd5937afc5d15e2178663f7ca1b63937059c35c10518c2d86290b6c0e6a`. The workload was deterministic and the host load uncontrolled. Each cell gives median / p95 wall time in milliseconds, across 20 runs.

| Sites | Ordinary | Shared | Forced fresh |
| --- | ---: | ---: | ---: |
| 4 | 335 / 414 | 331 / 445 | 384 / 705 |
| 8 | 613 / 682 | 468 / 533 | 680 / 717 |
| 16 | 1,307 / 2,586 | 849 / 1,305 | 1,405 / 2,992 |

All 60 comparisons agreed with no missing claims or unexpected outcomes. Implementation queries dropped from 1,120 to 480. All modes ran 1,120 precondition queries. Ordinary and shared each ran 96 caller queries, while forced fresh ran 192. The maximum reported RSS was 39,168 KiB in every row, which cannot resolve small memory differences.

Sharing reduced median wall time by 24% on the eight-site workload and 35% on the sixteen-site workload. The four-site control had no repeated implementations and showed a higher p95 with sharing. There is no reason to enable this option for graphs without repeated helpers. A separate eight-site, one-repetition run at 1 ms returned incomplete as intended in all 15 invocations. Those cases are outside the table.
