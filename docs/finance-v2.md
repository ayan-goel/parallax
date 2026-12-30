# Financial evaluation v2

A refuted induction step can start in an unreachable state. The second [finance inventory](../tools/finance-v2.json) pairs each state model with a history from reset. It measures two questions separately. Does the verifier find the expected refutations across all admitted inputs? Can the specified sequence actually demonstrate a fault?

## Reproduce

Use Linux, Python 3.9 or newer, the pinned Rust toolchain and Z3. Run from the repository root on a stable worker. Use a fresh output path for each sweep.

```bash
cargo build --locked --release --workspace
python3 -B -m unittest discover -s tools
python3 -B tools/benchmark_finance.py --corpus-version 2 --repetitions 1 > target/finance-v2-regression.jsonl
python3 -B tools/benchmark_finance.py --corpus-version 2 --include-held-out > target/finance-v2-all.jsonl
```

Omitting `--corpus-version` keeps [v1](financial-evaluation.md) with the original case inventory, split and output. Use `--timeout-ms 1` for a separate incomplete-run check. Matching timeouts cannot pass validation. Successful trace execution never replaces a missing solver result.

## Frozen cases

V2 pins fixtures at commit `1e687da9c89d14f87ed6718d04cda9385845e017` and retains ordering seed 20261230. It retains all ten v1 cases and adds the five families below. Every family includes a passing model. The other cases must fail with exactly the specified refutations and a concrete witness per refutation. Every other claim must be proven.

| Family | Cases | Claims per case | Deliberate faults | First failing event in each supplied history |
| --- | ---: | ---: | --- | --- |
| [Interleaving](../examples/interleaving/README.md) | 2 | 10 | Stale commit | 4 |
| [Delivery](../examples/delivery/README.md) | 4 | 11 | Duplicate, redirected payload, wrong acknowledgement | 15, 4, 7 |
| [In-flight keys](../examples/inflight/README.md) | 5 | 15 | Wrong key, cross-delivery, duplicate, overbooking | 5, 3, 13, 2 |
| [Provider gap](../examples/provider-gap/README.md) | 3 | 10 | Retry without checking, skip without checking | 4, 3 |
| [Late settlement](../examples/late-settlement/README.md) | 3 | 13 | Retry too early, suppress retry after final decline | 3, 5 |

The two-key overbooking case changes the second request to 51 cents after reserving 50 on a 100-cent payment. Its altered history is serialized as compact, sorted JSON and gets its own digest. All other histories retain the original bytes. The [inventory](../tools/finance-v2.json) distinguishes the full set of inductive refutations from the first observed failing IDs in each trace. One history need not reach every failed obligation. For example, a misdirected reply refutes the rules on both keys under induction but the selected history demonstrates only B's failure.

The original four reservations cases remain the public holdout. All other cases are regressions. These are synthetic cases already used in development. They cannot estimate generalization to unseen payment systems.

## Denominators per repetition

| Selection | Cases | Known faults | Distinct case/claim pairs | Verification calls | Claim attempts | Solver queries | Trace calls | Reproduced failures |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Regression | 23 | 15 | 262 | 27 | 282 | 552 | 21 | 14 |
| Including held out | 27 | 18 | 318 | 31 | 338 | 664 | 25 | 17 |

Each repetition makes three paired fee comparisons and expects six cache hits. The faulty fee has no transition history. Its compiled reproduction is covered separately by the [offline walkthrough](fee-review.md). State checks include IND-BASE and IND-STEP. A complete state proof or refutation uses two queries per claim. The [reducer](trace-reduction.md) uses no solver.

## Reading a result

Read the final `summary` and check `valid` before using timings. The [original metrics](financial-evaluation.md#reading-the-json-lines) still count verification work alone. Each state row has a separate `trace` object with elapsed wall time, peak RSS in KiB, history digest, expected and observed first failure, original event count, retained positions and issues. A trace issue invalidates the whole run. A missing summary is incomplete. Peak memory uses Linux wait4 high-water accounting and cannot establish a simultaneous process-tree bound.

`trace_invocations` counts separate trace commands. `reproduced_failures` counts validated failing histories across repetitions. `trace_events` sums all validated original event counts, including passing histories. `retained_events` counts events in successful reductions only. Neither total is a count of solver calls. A changed release binary between initial and final digest checks invalidates the sweep. See [decision 0080](decisions/0080-finance-reachability.md).

## Cloud sample on 2026-12-30

Three repetitions used Rust 1.88.0, Z3 4.15.4, Python 3.12.3, a 5,000 ms per-query budget and the default seed. The shared Linux x86-64 worker reported a Xeon Platinum 8559C and four CPUs in affinity. Release binary SHA-256 was `364d49e67ad8e41ed06d4db18b3f1a66ae225621695817bce0d4c5d73027feb2`. Other host load was uncontrolled.

All 27 cases matched their expected outcomes. Zero of the 18 known faults passed. The 93 verification invocations accounted for 1,014 claims, with 906 proofs and 108 refutations. Across 318 distinct case and claim pairs, 283 were always proven. None were missing or unresolved. The CLI issued 1,992 solver queries. All 18 eligible hits occurred and all nine paired checks agreed with forced verification.

Each of the 17 faulty state cases reproduced its expected first failure on every repetition. The 75 trace commands processed 858 events with no validation failures. Of those, 624 events belonged to failing histories. The reductions retained 204 events across the 51 reproductions.

| Mixed workload | Invocations | Median ms | p95 ms | Peak RSS KiB |
| --- | ---: | ---: | ---: | ---: |
| Verification | 93 | 1,465.88 | 5,613.39 | 46,580 |
| Trace and reduction | 75 | 22.01 | 134.46 | 29,824 |

These aggregate times mix different models and modes. They do not predict one case's latency. A separate v2 regression repetition matched all 23 cases. A single default v1 repetition retained its six cases and 136 queries. At 1 ms all 282 v2 regression claim observations were unknown and the driver correctly exited 2 despite successful history execution.

For the state entries alone, [measure state proof reuse](state-cache.md) against both ordinary and forced fresh induction. This separate comparison leaves the finance v2 trial counts unchanged.
