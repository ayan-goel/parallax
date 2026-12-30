#!/usr/bin/env python3
"""Check repeatability of impact explanations on three 4,096-node workloads."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import runpy
import sys
import tempfile
from time import perf_counter_ns


# Load the same synthetic workload directly, without creating __pycache__.
WORKLOAD = runpy.run_path(str(Path(__file__).with_name("benchmark_cache.py")))
CLI = WORKLOAD["CLI"]
CASES = ("small", "shared", "spec")
SHAPES = ("wide", "deep", "diamond")


def measure(args, sample=None):
    # Both fresh verifications and JSON serialization are inside the clock.
    # A temporary file avoids blocking the writer on a full output pipe.
    with tempfile.TemporaryFile() as output:
        actions = [(os.POSIX_SPAWN_DUP2, output.fileno(), 1)]
        start = perf_counter_ns()
        pid = os.posix_spawn(args[0], args, os.environ, file_actions=actions)
        try:
            if sample is not None:
                sample(pid)
        finally:
            _, status, usage = os.wait4(pid, 0)
        elapsed = perf_counter_ns() - start
        output.seek(0)
        report = json.load(output)
    metrics = {
        "wall_ms": round(elapsed / 1e6, 2),
        "peak_rss_kib": usage.ru_maxrss,
        "solver_calls": report["before_solver_calls"] + report["after_solver_calls"],
        "exit": os.waitstatus_to_exitcode(status),
    }
    if sample is not None:
        metrics.update({
            "before_solver": report["before"]["solver_version"],
            "engine": [report[side]["engine_version"] for side in ("before", "after")],
            "calls_per_side": [report[side + "_solver_calls"] for side in ("before", "after")],
            "removed": report["removed"],
            "decisions": [report[side]["decision"] for side in ("before", "after")],
        })
    # Exclude nondeterministic query times and the solver's choice of witness.
    claims = [
        {key: claim[key] for key in (
            "id", "revision", "action", "reason", "path", "outcome", "prediction_validated"
        )}
        for claim in report["claims"]
    ]
    for side in ("before", "after"):
        metrics[side] = [[r["id"], r["outcome"]] for r in report[side]["results"]]
    return claims, metrics, report["after"]["solver_version"]


def check(case, claims, metrics):
    expected = [["A", "proven"], ["B", "proven"], ["C", "proven"]]
    if metrics["before"] != expected or metrics["solver_calls"] != 12:
        raise RuntimeError("expected two full fresh verification runs")
    if case == "small":
        expected[0][1] = "refuted"
    if metrics["after"] != expected or [[c["id"], c["outcome"]] for c in claims] != expected:
        raise RuntimeError("unexpected changed outcomes or claim order")
    for claim in claims:
        name = claim["id"]
        path = claim["path"]
        if name.lower() in WORKLOAD["CASES"][case]:
            if claim["action"] != "reuse_candidate" or claim["prediction_validated"] is not True or path:
                raise RuntimeError(f"expected a validated reuse candidate for {name}")
        else:
            if claim["action"] != "rerun" or not path or not claim["reason"]:
                raise RuntimeError(f"missing invalidation explanation for {name}")
            if case == "spec":
                if path != ["revision"] or claim["revision"] != 2:
                    raise RuntimeError("expected a revision change")
            else:
                endpoint = "model.n0" if case == "shared" else "model.a"
                if path[0] != f"requirement.{name}.assert" or path[-1] != endpoint:
                    raise RuntimeError(f"wrong dependency path for {name}")


def command(directory, shape, case, timeout):
    args = [str(CLI), "impact", "--format", "json", "--timeout-ms", str(timeout)]
    for flag, revision in (("--spec", "cold"), ("--after-spec", case)):
        path = directory / f"{revision}-spec.json"
        path.write_text(json.dumps(WORKLOAD["specification"](revision)), encoding="ascii")
        args.extend([flag, str(path)])
    for flag, revision in (("--before", "cold"), ("--after", case)):
        path = directory / f"{revision}-model.json"
        path.write_text(json.dumps(WORKLOAD["model"](shape, revision, False)), encoding="ascii")
        args.extend([flag, str(path)])

    return args


def benchmark(directory, shape, case, timeout):
    args = command(directory, shape, case, timeout)
    first, left, solver = measure(args)
    second, right, other_solver = measure(args)
    stable = first == second and solver == other_solver
    # Compare paths in full before shortening them for the JSONL summary.
    digest = hashlib.sha256(json.dumps(first, sort_keys=True).encode()).hexdigest()
    print(json.dumps({
        "shape": shape, "case": case, "solver": solver, "stable": stable,
        "explanations_sha256": digest,
        "claims": [{
            "id": c["id"], "action": c["action"], "reason": c["reason"],
            "path_length": len(c["path"]), "endpoint": c["path"][-1] if c["path"] else None,
        } for c in first],
        "runs": [left, right],
    }), flush=True)
    if left["exit"] or right["exit"]:
        sys.exit(max(left["exit"], right["exit"]))
    if not stable:
        raise RuntimeError(f"{shape}/{case}: explanations or solver versions differ")
    check(case, first, left)
    check(case, second, right)


def main():
    if sys.platform != "linux":
        sys.exit("This benchmark uses Linux wait4 RSS accounting.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--shape", choices=SHAPES, help="run a single shape")
    parser.add_argument("--timeout-ms", type=int, default=5000, help="per-query budget")
    options = parser.parse_args()
    if options.timeout_ms <= 0:
        parser.error("--timeout-ms must be positive")
    print(json.dumps({
        "binary_sha256": hashlib.sha256(CLI.read_bytes()).hexdigest(),
        "platform": platform.platform(), "python": platform.python_version(),
        "cpus_in_affinity": len(os.sched_getaffinity(0)),
        "timeout_ms": options.timeout_ms, "nodes": 4096,
    }), flush=True)
    with tempfile.TemporaryDirectory() as directory:
        for shape in ([options.shape] if options.shape else SHAPES):
            for case in CASES:
                benchmark(Path(directory), shape, case, options.timeout_ms)


if __name__ == "__main__":
    main()
