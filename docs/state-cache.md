# Measure isolated proof reuse on state changes

The [state cache](state-replay.md#reuse-proofs-under-one-fixed-system) isolates each claim and may reuse a proof from a matching earlier model. A warm result can differ in cost for two reasons. Slicing changes the solver input, and a validated hit skips the solver. Compare ordinary fresh induction, cached induction and forced fresh isolated induction on the same ordered models to distinguish these effects.

## Reproduce the measurement

Use Linux with Python 3.11 or later, Z3 on PATH and a locked release build. Run from the repository root. Save the complete JSON lines outside the checkout.

```bash
set -eu
work=$(mktemp -d)
python3 tools/benchmark_state_cache.py --include-held-out --repetitions 3 > "$work/results.jsonl"
tail -7 "$work/results.jsonl"
```

This is a separate experiment over only the state entries in [finance v2](finance-v2.md). It does not change the existing benchmark or include the later receipt retirement example. By default the reservation holdout stays out. With the flag, one repetition covers eight baseline and 17 faulty models. The inputs and expected refutations come from the pinned inventory. Every family begins with the original passing model and proceeds through the listed edits. A changed model can use proofs from any earlier run in its own store. No previous run is assumed to have the same outcome as the baseline.

Each repetition and family gets new, separate temporary stores for the two isolated modes. The three modes rotate starting position by repetition. No parallel verification. The 5,000 ms per-query budget is configurable with `--timeout-ms`. The CLI timer includes startup, state expansion, verification, store access and JSON output. The Python reader runs after timing stops. Peak RSS uses the Linux wait4 maximum for each invocation, not summed process-tree memory. Times pool cases by phase and mode. The median reduces sensitivity to occasional slow process launches. The p95 is the observed nearest rank, so a small workload can have a noisy tail.

## Interpret results

Each run records its expected phase, case, timing, solver count, hit IDs and complete outcome map. Inspect the final summary before using the timings. Require stable tool and binary identities, exact ID accounting, approvals, expected refutation witnesses, correct decisions and query accounting. Every mode must agree on every outcome. A matching final pass or fail is insufficient. Missing or unknown results invalidate the measurement. Run with a zero budget as a negative control and expect exit 2 even if every mode agrees.

Keep these synthetic results separate from evidence replay. The benchmark checks agreement and cost. The [induction cache tests](../crates/parallax-cli/tests/induction_cache.rs) cover replay after the proof store disappears, archive history, system identity changes and rejection of substituted model evidence.

## Local measurement on 2026-12-30

Three repetitions with the holdout included on Linux x86-64, Intel Xeon Platinum 8559C, four CPUs in affinity, Python 3.12.3, Parallax 0.1.0 and Z3 4.15.4. The SHA-256 of the release binary was `3eb3a4e52e23ee6856038ff153bcad9620ebbd5319f54fa4d50b281e8c7d7a04`. The corpus digest was `0538b1070dbea5c71e66bfdf4bce55cf14494c1798a7c49b88f974266b23ea1d`.

| Phase | Mode | Runs | Claims | Hits | Queries | Median ms | p95 ms | Peak KiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Cold | Ordinary | 24 | 285 | 0 | 570 | 883.5 | 3459.3 | 46328 |
| Cold | Forced | 24 | 285 | 0 | 570 | 662.4 | 1678.9 | 46056 |
| Cold | Cached | 24 | 285 | 0 | 570 | 653.6 | 1649.6 | 46060 |
| Changed | Ordinary | 51 | 639 | 0 | 1278 | 1024.9 | 3151.6 | 46316 |
| Changed | Forced | 51 | 639 | 0 | 1278 | 701.1 | 2850.3 | 46060 |
| Changed | Cached | 51 | 639 | 285 | 708 | 478.2 | 1641.7 | 46064 |

All 75 triples agreed and all expected refutations appeared. The separate zero-budget run correctly marked all 63 invocations invalid across 21 non-holdout cases. For changed cases, cached verification saved 570 of 1,278 queries and finished faster than forced isolation in 46 of 51 paired runs. Five runs were slower. These timings describe the supplied synthetic sequence on a shared machine. The ordinary mode uses a different query encoding, so the entire time difference from ordinary mode cannot be attributed to reuse.
