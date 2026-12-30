#!/usr/bin/env python3
"""Compare fresh, cached and within-run proof sharing on the same graph revisions."""

import argparse
from collections import Counter
import math
import os
from pathlib import Path
import platform
from statistics import median
import sys
import tempfile

from graph_benchmark import CASES, CLI, FIXTURE, SHA256, SIZES, digest, emit, run, workload


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repetitions", type=int, default=4)
    parser.add_argument("--timeout-ms", type=int, default=5000)
    parser.add_argument("--sites", choices=SIZES, type=int)
    args = parser.parse_args()
    if not sys.platform.startswith("linux") or args.repetitions < 1 or not 0 < args.timeout_ms < 2**64:
        parser.error("requires Linux, positive repetitions and a positive u64 timeout")
    original = FIXTURE.read_bytes()
    if digest(original) != SHA256:
        parser.error("payment fixture drift")
    binary = digest(CLI.read_bytes())
    sizes = [args.sites] if args.sites else SIZES
    emit("environment", version=1, binary_sha256=binary, fixture_sha256=SHA256, sizes=sizes,
         cases=CASES, affinity=len(os.sched_getaffinity(0)), platform=platform.platform(),
         python=platform.python_version(), **vars(args))
    modes = ("ordinary", "shared", "fresh")
    counts = {mode: Counter() for mode in modes}
    versions = set()
    mismatches = invalid = missing = comparisons = 0
    for size in sizes:
        samples = {mode: [] for mode in modes}
        for repetition in range(args.repetitions):
            with tempfile.TemporaryDirectory() as root:
                # Separate stores avoid warming one variant with its competitor.
                # Reverse the timed pair each round to balance fixed-order effects.
                for mode in modes:
                    (Path(root) / mode).mkdir()
                order = modes if repetition % 2 == 0 else ("shared", "ordinary", "fresh")
                for case in CASES:
                    data, expected = workload(original, size, case)
                    rows = {}
                    for mode in order:
                        path = Path(root) / mode / "graph.json"
                        path.write_bytes(data)
                        row = run(path, digest(data), size, case, expected, args.timeout_ms,
                                  fresh=mode == "fresh", shared=mode == "shared")
                        rows[mode] = row
                        samples[mode].append(row)
                        versions.update(row["versions"])
                        counts[mode].update(row["queries"])
                        invalid += bool(row["issues"])
                        missing += len(row["missing"])
                    fields = ("exit", "decision", "outcomes", "missing", "proof_keys",
                              "contracts_sha256", "versions", "graph_sha256")
                    agree = all(rows[m][field] == rows["fresh"][field]
                                for m in modes[:2] for field in fields)
                    comparisons += 1
                    mismatches += not agree
                    emit("comparison", sites=size, case=case, repetition=repetition + 1,
                         order=order, agree=agree, **rows)
        for mode, rows in samples.items():
            # Retain the cold and broken cases. Median describes the mixed workload,
            # and nearest-rank p95 exposes slow invocations without dropping outliers.
            times = sorted(r["wall_ms"] for r in rows)
            emit("timing", sites=size, mode=mode, n=len(times), median_ms=median(times),
                 p95_ms=times[math.ceil(0.95 * len(times)) - 1],
                 peak_rss_kib=max(r["peak_rss_kib"] for r in rows))
    stable = digest(CLI.read_bytes()) == binary
    valid = stable and not (mismatches or invalid or missing) and len(versions) == 1
    emit("summary", valid=valid, comparisons=comparisons, missing=missing, disagreements=mismatches,
         unexpected=invalid, versions=sorted(versions, key=str), queries=counts, stable=stable)
    if mismatches or not stable:
        return 3
    return 0 if valid else 2


if __name__ == "__main__":
    sys.exit(main())
