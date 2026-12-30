# Measuring proof reuse on large dependency graphs

From the repository root, use Linux, Python 3.9 or later, the [development toolchain](development.md) and Z3 on PATH. The [driver](../tools/benchmark_cache.py) uses the Python standard library. No service, credentials or persistent proof store are needed.

```sh
cargo build --locked --release --workspace
python3 tools/benchmark_cache.py --timeout-ms 30000 > target/cache-results.jsonl
```

Keep the release binary and solver unchanged throughout a run. The per-query timeout defaults to 5,000 ms. Use the same setting when comparing results. Select a single graph with `--shape wide`, `--shape deep` or `--shape diamond`.

## Workload

Each synthetic model has one Boolean input, 4,089 named operations and three required equalities with default guards. References reuse node IDs, so these compile to 4,096 nodes. Every output must independently equal the input flag. The benchmark uses approval flags solely to exercise cache eligibility for these synthetic assertions, reviewed separately from the generator.

The first two outputs share one root and an interior graph. The third reads only the flag.

| Shape | Interior |
| --- | --- |
| Wide | 2,043 siblings read the root, then a balanced reduction joins them. |
| Deep | 4,085 successive operations read the previous result. |
| Diamond | 1,361 successive splits into two branches followed by a join, then two final operations. |

The root and outputs use Boolean AND. Each interior node tests one operand and returns the other in both branches. This exercises dependency tracking, encoding, parsing and reuse on large graphs while allowing simple solver reductions. It does little to measure the cost of hard arithmetic or complex branching.

Each shape starts with an empty private store. Each row below changes the original graph independently. Rows run in the listed order, retaining the store. Each ordinary invocation immediately precedes a forced rerun with identical files and `--fresh`.

| Case | Change from original | Expected reused IDs |
| --- | --- | --- |
| cold | Original with empty store | None |
| warm | Identical inputs | A, B, C |
| small | Invert A, which must now be refuted | B, C |
| large | Swap interior guard and value roles, replace AND with OR | None |
| spec | Increment only requirement B's revision | A, C |
| shared | Replace only the shared root's AND with OR | C |

## Interpreting the measurements

The first JSON line records the binary digest, platform, CPU affinity count, Python version, graph size and budget. Each subsequent line contains two CLI invocations. Compare `cached` and `fresh` for the same row. The driver checks ordered IDs, outcomes, process exit and overall decision against forced verification. It also checks expected outcomes, reused IDs and query counts. Every newly checked claim in this workload takes two solver queries. The version probe is excluded. A complete default sweep has 18 pairs, 36 invocations and 54 paired claim outcomes.

An incomplete invocation stops the sequence after printing its pair, with exit 2. Matching unknown outcomes can agree but do not satisfy the benchmark. Other mismatches fail the run. The two modes share a translator, verifier and solver. Their agreement cannot independently establish soundness.

- `wall_ms` measures process launch through completion, including serialization, report output to a temporary file, solver startup and store I/O. Input generation and Python report decoding are outside this interval.
- `peak_rss_kib` is the Linux `wait4` high-water mark for each invocation, including the largest waited-for descendant where applicable. It is not the sum of simultaneous process footprints. Process startup memory can set a floor.
- Cold refers to proof storage only. The OS cache can already be warm. Forced verification still accesses the store and writes proofs. This fixed-order sweep samples each case once. Repeat on an otherwise idle machine and record CPU model, quotas and other load before drawing latency conclusions. The driver launches one CLI process at a time.

For a separate solver stress test, run `python3 tools/benchmark_cache.py --shape deep --and-chain`. This substitutes 4,085 sequential ANDs for the interior conditionals. The large rewrite replaces them with ORs. Preserve incomplete rows and the original time budget when reporting this variant separately from the default workload.

## Cloud sample, 2026-12-29

One run used Parallax 0.1.0 in release mode on Linux x86-64, Z3 4.15.4, Python 3.12.14 and a 30,000 ms query budget. The Xeon Platinum 8573C worker had five logical CPUs in its affinity mask and a four-CPU quota. Shared host load was uncontrolled. Each cell gives ordinary verification followed by forced fresh verification. All 54 claim comparisons agreed, including the deliberate violations. The ordinary runs issued 60 queries in total against 108 forced queries. Timing includes both slowdowns and savings.

| Shape | Edit | Queries | Wall time (ms) | Peak RSS (KiB) |
| --- | --- | ---: | ---: | ---: |
| wide | cold | 6 / 6 | 941 / 1384 | 52424 / 52420 |
| wide | warm | 0 / 6 | 118 / 1054 | 24656 / 52424 |
| wide | small | 2 / 6 | 965 / 1229 | 75920 / 75920 |
| wide | large | 6 / 6 | 1346 / 1557 | 52416 / 52404 |
| wide | spec | 2 / 6 | 610 / 1457 | 52424 / 52424 |
| wide | shared | 4 / 6 | 1081 / 1602 | 52424 / 52424 |
| deep | cold | 6 / 6 | 1796 / 2122 | 52596 / 52596 |
| deep | warm | 0 / 6 | 157 / 1627 | 24508 / 52596 |
| deep | small | 2 / 6 | 469 / 1421 | 76396 / 76392 |
| deep | large | 6 / 6 | 1041 / 1419 | 52212 / 52212 |
| deep | spec | 2 / 6 | 498 / 1373 | 52596 / 52596 |
| deep | shared | 4 / 6 | 1201 / 1331 | 52596 / 52596 |
| diamond | cold | 6 / 6 | 913 / 1244 | 52596 / 52596 |
| diamond | warm | 0 / 6 | 115 / 1005 | 24940 / 52596 |
| diamond | small | 2 / 6 | 697 / 1515 | 76644 / 76640 |
| diamond | large | 6 / 6 | 1204 / 1279 | 52596 / 52596 |
| diamond | spec | 2 / 6 | 723 / 1292 | 52596 / 52596 |
| diamond | shared | 4 / 6 | 1291 / 1216 | 52596 / 52596 |

On this worker the shared diamond edit was slower with reuse despite saving two queries. The separate deep AND test at 5,000 ms stopped on the cold pair with exit 2 in both modes. A and B exceeded the query budget and C was proven. The runs took 10,264 and 10,258 ms respectively, each issuing four queries and peaking at 52,084 KiB. Keep this incomplete result separate from the 54 comparisons above.

## Impact explanation repeatability

Run the [impact driver](../tools/benchmark_impact.py) with the same prerequisites. It uses the graph generator above and no proof store.

```sh
python3 tools/benchmark_impact.py --timeout-ms 30000 > target/impact-results.jsonl
```

For each graph, compare the original with three independent changes. Inverting A must identify the changed output and refute A. Editing the shared root must explain why A and B both need checking. Raising B's requirement revision must only invalidate B. Each `impact` invocation checks both models afresh and tests every predicted reuse candidate against the new findings.

The driver runs each pair twice. It checks ordered IDs, revisions, predicted actions, reasons, full paths, outcomes and prediction validation for equality. Witness choices and timing can differ. It checks the expected invalidation endpoints and outcomes independently. Each JSON line after the environment header includes the explanation digest, path lengths, endpoints, both sets of measurements and solver version. A nonzero exit or a mismatch stops the run.

On release build `9bbbd55` with the same cloud toolchain and 30,000 ms budget, all 27 paired explanations matched, including a 4,088-element path in the deep graph. There were 18 invocations and 216 fresh queries. The table shows the longest path per pair, wall time for each invocation and the highest observed RSS of the two. The first wide runs overlapped other checks on the worker. These are individual observations under varying load. They establish neither an upper memory bound nor a latency distribution.

| Shape | Edit | Longest path | Wall time (ms) | Peak RSS (KiB) |
| --- | --- | ---: | ---: | ---: |
| wide | small | 2 | 6571 / 6089 | 75996 |
| wide | shared | 13 | 9235 / 3561 | 52340 |
| wide | spec | 1 | 3288 / 2765 | 52340 |
| deep | small | 2 | 3248 / 3283 | 76776 |
| deep | shared | 4088 | 3019 / 3530 | 52596 |
| deep | spec | 1 | 3148 / 2979 | 52596 |
| diamond | small | 2 | 2886 / 3402 | 76648 |
| diamond | shared | 2727 | 3462 / 3328 | 52596 |
| diamond | spec | 1 | 3140 / 2960 | 52596 |

## Process-tree memory and tail latency

The [impact profiler](../tools/profile_impact.py) runs the same three 4,096-node graphs and three edits in repeated serial rounds. It measures wall latency and samples the RSS of the CLI and its descendants together. Use Linux with a readable procfs, Python 3.9 or newer and a kernel that supports `pidfd_open`. Run the [sampler tests](../tools/test_profile_impact.py) before collecting measurements.

```sh
python3 -B tools/test_profile_impact.py
python3 -B tools/profile_impact.py --timeout-ms 30000 --repetitions 3 > target/impact-profile.jsonl
```

Use the release binary from the build above. Keep the executable, Z3 version, affinity mask and CPU quota fixed. Run on an otherwise idle worker without concurrent builds, tests or other benchmarks. Record the CPU model and any remaining load in the results. Include the first round. Select one graph or edit with `--shape` or `--case`. A short smoke check uses `--shape diamond --case shared --repetitions 2`. The default per-query budget is 5,000 ms. The command above uses 30,000 ms throughout.

The first JSON line records the binary digest, platform, Python version, affinity, mounted cgroup v2 CPU limit if present, sampling pause, timeout, case order and planned count. Each `run` line retains outcomes, tool versions, explanation digest, timing, memory and exit status. Each complete invocation requires six fresh solver queries per model. Explanations are compared in full before hashing. Compare only complete sweeps. A nonzero exit, incomplete check, unexpected outcome, changed explanation, inconsistent tool version or absence of a sampled descendant prevents a successful summary. A 1 ms timeout can exercise incomplete reporting.

A three-round sweep has 27 invocations, 324 solver queries and 81 candidate claim observations. The nine `summary` lines group by shape and edit. The p95 is the wall time at rank ⌈0.95 × count⌉ in ascending order. With three repetitions this is the maximum. Use at least 20 rounds for a tail estimate that can differ from the maximum, and repeat on comparably loaded workers before attributing a change to the verifier.

- `sampled_peak_tree_rss_kib` is the largest observed sum of resident pages across the CLI and all processes connected by parent IDs in a scan. Threads share an address space and contribute once per process. Shared pages can be counted by multiple processes. The earlier `peak_rss_kib` still reports the separate Linux high-water metric.
- `--sample-ms` controls the pause between scans, default 20 ms. Check `samples`, `samples_with_descendants`, `max_resident_processes`, `largest_gap_ms` and `sampler_cpu_ms` to assess coverage and observer cost. The sampler runs in the driver, outside the RSS sum and inside the wall interval.
- Scans are sequential and approximate. Brief allocations, short-lived or reparented descendants and PID reuse can escape detection. A scan can combine page counts from slightly different instants. Sampling cannot establish an upper bound or certify compliance with a memory limit. [Decision 0051](decisions/0051-impact-memory.md) describes the tradeoffs.

### Cloud profile on 2026-12-30

The Linux x86-64 worker used a Xeon Platinum 8573C, five CPUs in its affinity mask, a four-CPU cgroup quota, Rust 1.88, Python 3.12.14 and Z3 4.15.4. The release binary SHA-256 was `24ae50b31489d601561145a8cc3bc175a49a379eebf3977b8d8e6e0d006986cd`. The run used the command above and a 20 ms sampling pause. No concurrent release rebuild ran during the sweep. Background services and other activity on the shared worker were uncontrolled.

All 27 comparisons completed, with 81 candidate claim observations and 324 solver calls. Each group retained the same explanation and outcome across its three repetitions. The largest sample gap was 65.96 ms. Each invocation had at least 67 samples with a descendant. With three observations per group, the p95 is the largest observation. These numbers describe one serial run and cannot justify a parallel execution or memory budget.

| Shape | Edit | Median ms | p95 ms | Sampled peak tree RSS KiB |
| --- | --- | ---: | ---: | ---: |
| wide | small | 1610.27 | 2014.16 | 78,052 |
| wide | shared | 1603.34 | 1896.49 | 54,968 |
| wide | spec | 1698.53 | 1708.69 | 55,200 |
| deep | small | 1746.14 | 1933.61 | 76,416 |
| deep | shared | 1693.19 | 2138.07 | 55,412 |
| deep | spec | 1702.02 | 1766.37 | 55,192 |
| diamond | small | 1789.77 | 1931.06 | 78,756 |
| diamond | shared | 1966.43 | 2124.11 | 55,396 |
| diamond | spec | 1832.40 | 2655.57 | 55,392 |

## Competing publications

Run the [publication benchmark](../tools/bench_publication.py) from the root after the release build. Use the same Linux and Python prerequisites as above. It creates private temporary directories. Keep the binary and Z3 version fixed.

```sh
python3 -B tools/bench_publication.py > target/publication.jsonl
python3 -B -m unittest discover -s tools
```

Two independent stores provide fresh references for three Boolean identity claims. Only B changes revision, so two keys are shared and four keys are distinct. In each of four new stores, run both forced writers and then two warm readers. Serial runs start with the original revision. Concurrent runs release the two launches together. The wall interval covers both writer commands, including verification, publication and output. This does not measure time waiting for a lock.

- For entry pressure, seed 4,095 one-byte files. For byte pressure, seed 72 sparse files totaling 64 MiB minus one byte. These private placeholders exercise logical file size and count only. Give them identical old timestamps so the filename determines eviction order.
- Compare every outcome and obligation key with the appropriate independent fresh result. Check the identities and observed sizes of the surviving files. Test each warm hit against the exact writer's input digests, query prefix, queries and assignments. Timings can change the size of the serialized envelope between runs.
- Inspect the `origins` object per sample. Values are `cold` for the original and `spec` for the revised specification. With serial updates, shared keys must come from the last writer. Concurrent updates may leave different writers for different keys. Both readers must agree.

### Release observation

One run on 2026-12-30 used Linux x86-64, Parallax 0.1.0, Python 3.12.14, Z3 4.15.4 and a 5,000 ms per-query limit. All 48 claim comparisons matched, with 60 solver queries in 18 invocations and 24 warm hits. No skipped or inconclusive cases. Both schedules preserved all four proof keys.

| Pressure | Schedule | Evictions | Final entries | Logical bytes | Writer wall ms |
| --- | --- | ---: | ---: | ---: | ---: |
| Entries | Serial | 3 | 4,096 | 7,700 | 369.39 |
| Entries | Concurrent | 3 | 4,096 | 7,700 | 230.12 |
| Bytes | Serial | 4 | 72 | 67,108,375 | 377.13 |
| Bytes | Concurrent | 4 | 72 | 67,108,375 | 136.70 |

Both concurrent runs retained evidence for A from the revised writer and C from the original writer. The benchmark checks the identity of each claim independently. This single sample on a shared machine supports no general speedup claim. No cross-machine trust, file transfer or change to solver scheduling follows from [decision 0055](decisions/0055-publication-pressure.md).
