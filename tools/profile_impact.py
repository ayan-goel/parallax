#!/usr/bin/env python3
"""Profile repeated impact runs with sampled process-tree RSS on Linux."""

import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import runpy
import select
import statistics
import sys
import tempfile
from time import perf_counter_ns, process_time_ns


IMPACT = runpy.run_path(str(Path(__file__).with_name("benchmark_impact.py")))
PAGE_KIB = os.sysconf("SC_PAGE_SIZE") // 1024


def pids():
    return {name for name in os.listdir("/proc") if name.isdecimal()}


def snapshot(root, existing):
    # A task created before the CLI cannot be its child. Most workers have
    # hundreds of unrelated processes. Avoid opening all their stat files.
    current = pids()
    existing.intersection_update(current)
    children = {}
    rss = {}
    for pid in (current - existing) | {root}:
        try:
            with open(f"/proc/{pid}/stat", "rb") as f:
                # Field 2 (comm) can contain spaces and parentheses.
                fields = f.read().rpartition(b") ")[2].split()
        except (FileNotFoundError, ProcessLookupError):
            continue  # A short-lived process can exit between list and open.
        children.setdefault(fields[1].decode("ascii"), []).append(pid)
        rss[pid] = int(fields[21]) * PAGE_KIB  # Linux stat field 24.
    total = live = 0
    pending = [root]
    while pending:
        pid = pending.pop()
        if rss.get(pid, 0) > 0:
            total += rss[pid]
            live += 1
        pending.extend(children.get(pid, []))
    return total, live


class Sampler:
    """Wait on the CLI's pidfd, taking one tree sample per polling interval."""

    def __init__(self, interval_ms):
        self.interval_ms = interval_ms
        self.existing = pids()
        self.metrics = {}

    def __call__(self, pid):
        started = process_time_ns()
        previous = perf_counter_ns()
        peak = processes = count = gaps = child_samples = 0
        fd = os.pidfd_open(pid)
        try:
            ready = select.poll()
            ready.register(fd, select.POLLIN)
            while True:
                total, live = snapshot(str(pid), self.existing)
                count += 1
                child_samples += int(live > 1)
                peak = max(peak, total)
                processes = max(processes, live)
                now = perf_counter_ns()
                gaps = max(gaps, now - previous)
                previous = now
                if ready.poll(self.interval_ms):
                    gaps = max(gaps, perf_counter_ns() - previous)
                    break
        finally:
            os.close(fd)
        self.metrics = {
            "sampled_peak_tree_rss_kib": peak, "max_resident_processes": processes,
            "samples": count, "samples_with_descendants": child_samples,
            "largest_gap_ms": round(gaps / 1e6, 3),
            "sampler_cpu_ms": round((process_time_ns() - started) / 1e6, 3),
        }


def summary(shape, case, rows):
    walls = sorted(row["wall_ms"] for row in rows)
    return {
        "kind": "summary", "shape": shape, "case": case, "count": len(rows),
        "median_ms": round(statistics.median(walls), 3), "p95_ms": walls[math.ceil(.95 * len(rows)) - 1],
        "sampled_peak_tree_rss_kib": max(r["sampled_peak_tree_rss_kib"] for r in rows),
        "solver_calls": sum(r["solver_calls"] for r in rows),
    }


def validate(case, claims, run):
    if run["exit"]:
        return "CLI failed or comparison incomplete"
    if not run["stable"]:
        return "claim explanations, outcomes or tool versions changed"
    if not run["samples_with_descendants"]:
        return "no concurrent child observed, use a shorter sampling interval"
    if run["calls_per_side"] != [6, 6] or run["removed"]:
        return "unexpected solver counts or omitted claims"
    if run["decisions"] != ["pass", "fail" if case == "small" else "pass"]:
        return "unexpected verification decision"
    for claim in claims:
        expected = 2 if case == "spec" and claim["id"] == "B" else 1
        if claim["revision"] != expected:
            return "unexpected requirement revision"
    try:
        IMPACT["check"](case, claims, run)
    except RuntimeError as error:
        return str(error)
    return None


def profile(directory, shapes, cases, options, binary):
    baseline = {}
    rows = {}
    versions = None
    for repetition in range(1, options.repetitions + 1):
        for shape in shapes:
            for case in cases:
                args = IMPACT["command"](directory, shape, case, options.timeout_ms)
                sampler = Sampler(options.sample_ms)
                claims, run, solver = IMPACT["measure"](args, sampler)
                key = shape, case
                if versions is None:
                    versions = run["engine"][0], solver
                engine, backend = versions
                stable = (bool(engine and backend) and run["engine"] == [engine, engine]
                          and solver == run["before_solver"] == backend
                          and claims == baseline.setdefault(key, claims))
                run.update(sampler.metrics)
                run.update({
                    "kind": "run", "shape": shape, "case": case, "repetition": repetition,
                    "solver": solver, "stable": stable,
                    "explanations_sha256": hashlib.sha256(
                        json.dumps(claims, sort_keys=True).encode()
                    ).hexdigest(),
                })
                run["diagnostic"] = validate(case, claims, run)
                print(json.dumps(run), flush=True)
                if run["diagnostic"]:
                    return run["exit"] if run["exit"] in (2, 3) else 1
                rows.setdefault(key, []).append(run)
    if hashlib.sha256(IMPACT["CLI"].read_bytes()).hexdigest() != binary:
        sys.exit("release executable changed during the sweep")
    for (shape, case), runs in rows.items():
        print(json.dumps(summary(shape, case, runs)))
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--shape", choices=IMPACT["SHAPES"], help="select one graph")
    parser.add_argument("--case", choices=IMPACT["CASES"], help="select one edit")
    parser.add_argument("--repetitions", type=int, default=3, help="serial rounds (minimum 2)")
    parser.add_argument("--timeout-ms", type=int, default=5000, help="per-query budget")
    parser.add_argument("--sample-ms", type=int, default=20, help="pause between tree scans")
    options = parser.parse_args()
    if options.repetitions < 2 or min(options.sample_ms, options.timeout_ms) < 1:
        parser.error("repeat at least twice with positive sampling and solver budgets")
    if sys.platform != "linux" or not hasattr(os, "pidfd_open"):
        parser.error("requires Linux pidfd_open and procfs")
    os.close(os.pidfd_open(os.getpid()))
    shapes = [options.shape] if options.shape else IMPACT["SHAPES"]
    cases = [options.case] if options.case else IMPACT["CASES"]
    quota = Path("/sys/fs/cgroup/cpu.max")
    binary = hashlib.sha256(IMPACT["CLI"].read_bytes()).hexdigest()
    print(json.dumps({
        "kind": "environment", "version": 1, "nodes": 4096,
        "binary_sha256": binary,
        "platform": platform.platform(), "python": platform.python_version(),
        "cpu_affinity": sorted(os.sched_getaffinity(0)),
        "cpu_max": quota.read_text().strip() if quota.is_file() else None,
        "sample_ms": options.sample_ms, "timeout_ms": options.timeout_ms,
        "shapes": shapes, "cases": cases, "repetitions": options.repetitions,
        "planned_invocations": len(shapes) * len(cases) * options.repetitions,
    }), flush=True)
    with tempfile.TemporaryDirectory() as directory:
        return profile(Path(directory), shapes, cases, options, binary)


if __name__ == "__main__":
    sys.exit(main())
