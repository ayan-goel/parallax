# Synthetic finance evaluation v1

Use [version 2](finance-v2.md) for additional state models and concrete histories. Version 1 remains the default.

The [Linux driver](../tools/benchmark_finance.py) measures local model verification, induction and proof reuse. It requires Python 3.9 or newer, the Rust [development toolchain](development.md) and Z3 on PATH. It uses only the Python standard library. There are no provider requests or network dependencies during evaluation.

Run from the repository root. Use the first command after the build for development and the second for a separately labeled full evaluation.

```sh
cargo build --locked --release --workspace
python3 tools/benchmark_finance.py > target/finance-regression.jsonl
python3 tools/benchmark_finance.py --include-held-out > target/finance-all.jsonl
```

The [frozen corpus](../tools/finance-v1.json) identifies the reviewed fixtures at commit `50265587e6d1a3ae7da8ceea3d4e957493dbd05e`. It records exact input digests, mutations, expected refutations, the split and an ordering seed. The driver checks the corpus digest and copies the selected fixtures into a temporary directory after checking their digests. A mutation replaces exactly one named binding expression. Its compact, key-sorted JSON has a separate digest in the run output. Change the corpus version to change these denominators or semantics. These local checks assume a trusted checkout and release binary.

## Case inventory

Each family includes a passing baseline. The remaining cases must fail with the exact refutations below and concrete witnesses for each refuted ID. Every other claim must be proven. The state examples include two generated induction obligations apiece.

| Family | Split | Required IDs per case | Change | Expected refutations |
| --- | --- | ---: | --- | --- |
| [Fees](fees.md) | Regression | 5 | Discount includes equality | FEE-01 |
| [Refunds](../examples/refunds/README.md) | Regression | 9 | Reissue on a matching retry | REF-05 |
| [Settlement](../examples/settlement/README.md) | Regression | 13 | Replenish on a repeated notice | SET-03, SET-10, IND-STEP |
| [Reservations](../examples/reservations/README.md) | Held out | 14 | Ignore pending commitments | RSV-08, RSV-11, IND-STEP |
| Reservations | Held out | 14 | Lose an unsent reservation | RSV-07 |
| Reservations | Held out | 14 | Trust a volatile acknowledgement | RSV-05, RSV-11, IND-STEP |

The default run excludes the entire reservations family. This split reserves more complex cases for explicit benchmarking. All cases are public synthetic examples with existing regression tests. They provide no estimate of generalization to unseen projects or of agent quality. A counterexample to induction does not itself establish reachability. The linked examples provide the accompanying histories from reset.

## Repetitions and denominators

The seed orders families once per repetition. Each repetition starts with a new proof store. Fee trials run in fixed order, first cold, then unchanged and warm, then with the threshold edit. Each ordinary fee trial immediately precedes `--fresh` on the same inputs and directory. Compare every ID, outcome, overall decision, exit code and engine and solver version. Only FEE-03 should survive the edit. State trials use `induct` without reuse.

| Selection | Cases | Known violating cases | Distinct case and claim pairs | Invocations per repetition | Claim observations per repetition | Expected solver queries per repetition |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Regression | 6 | 3 | 54 | 10 | 74 | 136 |
| Including held out | 10 | 6 | 110 | 14 | 130 | 248 |

The default is three repetitions with 5,000 ms per solver query. Override with `--repetitions N` and `--timeout-ms N` using positive integers. Queries count attempted feasibility and violation checks, excluding solver version probes and reused evidence. In a complete run each repetition has 6 expected hits and 3 paired comparisons. Cold refers only to proof storage. The OS may already cache the artifacts.

## Reading the JSON lines

- `environment` gives version, digests, platform, affinity, Python, seed, selected families and options. Record the CPU model, resource quotas and competing workloads when comparing timings.
- `run` retains the case, split, repetition, mode, engine and solver versions, outcomes and reasons, witness IDs, eligible and actual hits, query count, exit, elapsed time, peak memory and validation issues. A missing outcome counts as `not_run` and appears in `missing`. Explicit unknown and unsupported outcomes remain distinct. Refutation witnesses are counted from the engine report. This driver performs no independent certificate check.
- `timing` groups elapsed times by case and mode, reports the sample count, median, nearest-rank p95 and highest peak RSS. Both fresh baseline fee trials contribute to the same timing group. Linux `wait4` measures peak KiB for a process or its largest waited-for descendant. It cannot measure their combined simultaneous footprint. Wall time includes CLI launch, solver startup, proof store access and report output. It excludes fixture preparation and Python report decoding. Few samples make the p95 sensitive to one slow trial.
- `summary` reports distinct cases and claim pairs, pairs proven in every trial, all observed outcome counts, missing IDs, distinct incorrectly accepted cases, invocation failures, total queries, unmeasured runs, reuse and comparison counts. Repetitions never increase the count of distinct known faults. Read `valid` even if all pairs agree. Matching timeouts cannot satisfy the expected outcomes.

Exit 0 requires a completed sweep with no mismatched results, missing IDs, accepted violations, inconsistent versions or unexpected reuse. Exit 2 signals an invalid measured run or invalid options. A setup or input error may abort before a summary exists. Treat any absent summary as an incomplete evaluation. No benchmark outcome has release authority. See [evaluation criteria](evaluation.md) and the separate [large dependency graph measurements](cache-benchmark.md).

## Cloud sample, 2026-12-30

A full sweep with seed 20261230 and a 5,000 ms query budget ran on a shared Linux x86-64 worker with a Xeon Platinum 8573C, five CPUs in its affinity mask and a four-CPU quota. The tools were Parallax 0.1.0 in release mode, Z3 4.15.4 and Python 3.12.14. Binary SHA-256 was `74bdf971cf8cdb125932fe70f1fd74535ef0b32d8c36f32672ff56dee9bc4cfd`. Other host workloads were uncontrolled. With only three or six timings per row, the p95 equals the observed maximum.

All 10 cases matched expectations across 42 invocations. Zero of six violating cases passed. Of 110 distinct case and claim pairs, 98 were always proven and 12 were consistently refuted. The 390 observations comprised 351 proofs and 39 refutations with witnesses. There were no missing or unknown results. The CLI issued 744 solver queries and reused all 18 expected proofs. All nine paired comparisons agreed with forced verification.

| Case | Mode | Samples | Median ms | p95 ms | Peak RSS KiB |
| --- | --- | ---: | ---: | ---: | ---: |
| fees/baseline | cold | 3 | 205.4 | 258.0 | 31424 |
| fees/baseline | fresh | 6 | 194.1 | 242.6 | 31424 |
| fees/baseline | warm | 3 | 9.8 | 13.0 | 19968 |
| fees/threshold | changed | 3 | 157.5 | 171.4 | 31680 |
| fees/threshold | fresh | 3 | 191.6 | 207.1 | 31680 |
| refunds/baseline | induct | 3 | 381.8 | 407.1 | 31552 |
| refunds/duplicate | induct | 3 | 379.2 | 397.6 | 31444 |
| reservations/baseline | induct | 3 | 1160.7 | 1183.2 | 38040 |
| reservations/duplicate | induct | 3 | 1166.6 | 1234.9 | 37912 |
| reservations/lost | induct | 3 | 1097.8 | 1098.4 | 38040 |
| reservations/overbook | induct | 3 | 1127.2 | 1456.7 | 38040 |
| settlement/baseline | induct | 3 | 949.1 | 1041.2 | 37532 |
| settlement/replenish | induct | 3 | 729.0 | 761.3 | 37532 |
