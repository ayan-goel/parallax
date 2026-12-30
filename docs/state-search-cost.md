# Measuring bounded search preparation

The [prepared interpreter](decisions/0044-search-compilation.md) shares one pair of compiled programs within a single search. Its controls are the same [history limits](decisions/0022-bounded-search.md) and the same event order. The test below measures the entire CLI call, including input parsing, simulation, digest generation and JSON serialization.

## Reproduce

Use Linux with Python 3.9 or later and the pinned Rust 1.88 toolchain. Run from the repository root with commit `53c0174` available. The commands use a private copy of the older CLI to isolate just the changed interpreter files. They leave the checkout unchanged. The driver needs no credentials or solver. Install Z3 for the separate search tests.

```sh
set -eu
work=$(mktemp -d)
git archive 53c0174 | tar -x -C "$work"
export CARGO_TARGET_DIR="$work/target"
cargo build --release --locked -p parallax-cli --manifest-path "$work/Cargo.toml"
cp "$work/target/release/parallax" "$work/baseline"
cp crates/parallax-engine/src/trace.rs "$work/crates/parallax-engine/src/"
cp crates/parallax-engine/src/trace/search.rs "$work/crates/parallax-engine/src/trace/"
cargo build --release --locked -p parallax-cli --manifest-path "$work/Cargo.toml"
python3 tools/benchmark_state_search.py --baseline "$work/baseline" \
  --candidate "$work/target/release/parallax" > "$work/search.jsonl"
cargo test --locked -p parallax-engine --test search --test search_equivalence
```

The [driver](../tools/benchmark_state_search.py) uses alternating process order for six pairs per case. Each pair gets the same files, depth and event order. Any unexpected exit, status, history count or difference in the complete JSON bytes fails the run. The first line records the platform, CPU affinity, binary digests and repetitions. Each case includes all wall times, median per binary, report digest and checked history count. There is no warm-up or discarded invocation. The p95 is the nearest rank, the maximum with six samples. The Linux `wait4` peak RSS is the highest observation per executable for a case. Process startup can set a floor. The search invokes no subprocesses or solver and has no time budget beyond its explicit history bounds.

## Workloads

- The [overlapping refund](../examples/interleaving/README.md) cases use four choices through depth four. The rechecked model exhausts the competing alphabet. The stale model stops on the first capacity violation and the first conflicting retry in separate runs.
- The [recovery](../examples/recovery/README.md) models use four actions through depth three with a fixed 40-cent request.
- The [refund](../examples/refunds/README.md) model uses the two equal requests in its supplied history through depth two. The driver replaces the next balance with division by zero. The first transition stops with an undefined successor and exit 2.

## One paired run

On 2026-12-30 the shared Linux x86-64 cloud worker reported a Xeon Platinum 8573C and five CPUs in affinity. The test used Rust 1.88, Python 3.12.14 and the release settings above. Both binaries used the same source snapshot of `53c0174` except for the two trace files. All 36 paired outputs were byte-identical, including the original histories, digests, stopping reasons and checked counts. Each executable examined 4,086 histories in total across 36 invocations. The reported peak RSS was 19,912 KiB for both binaries on every case. This includes the spawn high-water mark and cannot distinguish their interpreter working sets.

| Case | Histories per call | Recompile median ms | Prepared median ms | Recompile p95 ms | Prepared p95 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| full | 341 | 253.49 | 95.62 | 495.75 | 231.68 |
| capacity | 113 | 141.84 | 35.44 | 213.74 | 65.02 |
| retry | 113 | 98.22 | 17.39 | 121.91 | 36.53 |
| safe_send | 85 | 55.76 | 15.95 | 79.67 | 40.42 |
| double_send | 27 | 30.17 | 11.76 | 52.05 | 14.84 |
| undefined | 2 | 12.12 | 16.61 | 18.02 | 29.02 |

The five longer searches had lower median and p95 latency in this run. The two-history incomplete case was slower. Startup and unrelated concurrent builds can affect these small samples. This measurement supports eliminating repeated preparation at the existing bounds. It gives no estimate for larger bounds, other workloads or production latency.

## Adjacent history prefixes

The [prefix experiment](decisions/0077-search-prefixes.md) keeps the same preparation, word order and limits. It reuses the exact common beginning of the previous successful word. To compare against the prior release, run in Bash from the repository root on Linux with Python 3.9 or later and Rust 1.88. Keep the worker free of other builds during the paired run.

```bash
set -eu
work=$(mktemp -d)
git archive ca22300 | tar -x -C "$work"
cargo build --release --locked -p parallax-cli --manifest-path "$work/Cargo.toml"
cargo build --release --locked -p parallax-cli
python3 -B tools/benchmark_state_search.py --baseline "$work/target/release/parallax" \
  --include-provider-gap --repetitions 20 > "$work/search.jsonl"
```

The optional workload v2 adds the [provider crash](../examples/provider-gap/README.md) alphabet at 40 cents through depth five. The final lookup should exhaust 1,365 histories, blind retry should fail at 115 and skipping should fail at 35. Without the flag the six v1 cases and output version remain unchanged. Compare the full JSON bytes, not only the exit or number of histories. Repetition order alternates. Count each case once per executable per repetition. Peak RSS uses the same Linux high-water metric described above.

### Prefix results on 2026-12-30

The release binaries ran on a shared Linux x86-64 worker with a Xeon Platinum 8559C, four CPUs in affinity, Python 3.12.3 and Rust 1.88.0. Host load was uncontrolled. The baseline used the code at `ca22300` and had SHA-256 `bd3ec08819f56d3cc9cd3cb6af19acc7dfaf5f0ccca1ba614b87f1e46845eeb5`. The candidate had SHA-256 `059e0f96590caed4ff2c8b737530f48ad8f51440e7371c98374269071e749873`. The six-repetition smoke run matched all 54 pairs. The separate 20-repetition sweep below matched all 180 report pairs byte for byte, including the incomplete cases. Each executable checked 43,920 histories during this sweep.

| Case | Histories | Old median ms | Shared median ms | Old p95 ms | Shared p95 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| full | 341 | 43.76 | 22.40 | 71.09 | 49.80 |
| capacity | 113 | 14.58 | 11.56 | 38.43 | 19.51 |
| retry | 113 | 20.86 | 14.32 | 32.39 | 24.07 |
| safe_send | 85 | 8.90 | 10.17 | 32.87 | 20.10 |
| double_send | 27 | 5.94 | 6.41 | 13.09 | 15.24 |
| undefined | 2 | 6.66 | 5.41 | 11.41 | 13.77 |
| final_lookup | 1,365 | 92.69 | 35.89 | 129.87 | 63.35 |
| always_retry | 115 | 10.41 | 9.25 | 22.50 | 15.05 |
| always_skip | 35 | 7.51 | 6.75 | 11.16 | 13.25 |

The longest search reduced median time by 61% and p95 by 51%. The full interleaving search also improved. Two shorter searches had higher medians and three had higher p95 values. Process startup and host load can dominate small cases. Peak reported RSS was 28,800 KiB in every group for both binaries. This high-water mark cannot resolve small allocation differences or establish an upper bound for a larger search. The limits remain unchanged.
