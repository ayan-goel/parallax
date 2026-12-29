#!/usr/bin/env python3
"""Measure release-mode proof reuse on synthetic 4,096-node Boolean graphs."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import sys
import tempfile
from time import perf_counter_ns


CLI = Path(__file__).resolve().parents[1] / "target/release/parallax"
OUTPUTS = ("a", "b", "c")
# Expected reuse relative to the original graph. Each scenario makes a distinct edit.
CASES = {"cold": "", "warm": "abc", "small": "bc", "large": "", "spec": "ac", "shared": "c"}


def ref(name):
    return {"ref": name}


def specification(case):
    # Synthetic approvals exercise cache eligibility only. Expected behavior
    # is independent of graph shape, operator choices and cache history.
    return {
        "version": 1,
        "scope": "Synthetic cache benchmark. Each output copies the input flag.",
        "inputs": [{"name": "flag", "type": "bool"}],
        "outputs": [{"name": name, "type": "bool"} for name in OUTPUTS],
        "requirements": [
            {
                "id": name.upper(),
                "revision": 2 if case == "spec" and name == "b" else 1,
                "required": True,
                "approved": True,
                "description": f"Output {name} equals the input.",
                "assert": {"eq": [ref(name), ref("flag")]},
            }
            for name in OUTPUTS
        ],
    }


def model(shape, case, and_chain):
    nodes = []
    op = "or" if case == "large" else "and"

    def bind(left, right, name=None, operator=None):
        name = name or f"n{len(nodes)}"
        if operator or and_chain:
            value = {operator or op: [ref(left), ref(right)]}
        else:
            # Retain both graph edges while keeping the Boolean reasoning
            # simple. Swap guard and value roles for the large rewrite.
            if case == "large":
                left, right = right, left
            value = {"if": [ref(left), ref(right), ref(right)]}
        nodes.append({"name": name, "value": value})
        return name

    root = bind("flag", "flag", operator="or" if case == "shared" else op)
    tip = root
    if shape == "wide":
        level = [bind(root, "flag") for _ in range(2043)]
        while len(level) > 1:
            pairs = zip(level[::2], level[1::2])
            level = [bind(a, b) for a, b in pairs] + (level[-1:] if len(level) % 2 else [])
        tip = level[0]
    elif shape == "diamond":
        for _ in range(1361):
            tip = bind(bind(tip, "flag"), bind("flag", tip))
    # A chain of 4,085 for deep, two final nodes for diamond, none for wide.
    while len(nodes) < 4086:
        tip = bind(tip, "flag")
    if case == "small":
        nodes.append({"name": "a", "value": {"not": ref(tip)}})
    else:
        bind(tip, "flag", "a", op)
    bind("flag", tip, "b", op)
    bind("flag", "flag", "c", op)
    # References alias earlier nodes. Each binding adds one operation.
    # One input plus three default guards and three equalities add seven.
    if len(nodes) + 7 != 4096:
        raise RuntimeError("unexpected graph size")
    return {"version": 1, "bindings": nodes}


def measure(directory, fresh, timeout_ms):
    args = [
        str(CLI), "verify",
        "--spec", str(directory / "spec.json"),
        "--model", str(directory / "model.json"),
        "--format", "json", "--cache-dir", str(directory / "cache"),
        "--timeout-ms", str(timeout_ms),
    ]
    if fresh:
        args.append("--fresh")
    # Large SMT reports can fill a pipe. Wait on this child only and parse
    # its output after the timed interval. No shell or cumulative RSS counter.
    with tempfile.TemporaryFile() as output:
        actions = [(os.POSIX_SPAWN_DUP2, output.fileno(), 1)]
        start = perf_counter_ns()
        pid = os.posix_spawn(args[0], args, os.environ, file_actions=actions)
        _, status, usage = os.wait4(pid, 0)
        elapsed = perf_counter_ns() - start
        output.seek(0)
        report = json.load(output)
    code = os.waitstatus_to_exitcode(status)
    if report["exit_code"] != code or report["cache"]["forced_fresh"] != fresh:
        raise RuntimeError("CLI status or requested verification mode disagrees with report")
    results = report["results"]
    return {
        "wall_ms": round(elapsed / 1e6, 2),
        "peak_rss_kib": usage.ru_maxrss,
        "solver_calls": report["cache"]["solver_calls"],
        "reused": [r["id"] for r in results if r["cache"]["reused"]],
        "outcomes": [[r["id"], r["outcome"]] for r in results],
        "reasons": {r["id"]: r["reason"] for r in results if r["reason"]},
        "decision": report["decision"],
        "exit": code,
        "solver": report["solver_version"],
        "engine": report["engine_version"],
    }


def benchmark(directory, shape, case, options):
    for filename, data in [
        ("spec.json", specification(case)),
        ("model.json", model(shape, case, options.and_chain)),
    ]:
        (directory / filename).write_text(json.dumps(data), encoding="ascii")
    cached = measure(directory, False, options.timeout_ms)
    fresh = measure(directory, True, options.timeout_ms)
    expected = [
        [name.upper(), "refuted" if case == "small" and name == "a" else "proven"]
        for name in OUTPUTS
    ]
    agree = all(cached[key] == fresh[key] for key in ("outcomes", "decision", "exit"))
    row = {"shape": shape, "case": case, "agree": agree, "cached": cached, "fresh": fresh}
    print(json.dumps(row), flush=True)
    if 2 in (cached["exit"], fresh["exit"]):
        print(f"{shape}/{case}: incomplete verification, stopping", file=sys.stderr)
        sys.exit(2)
    if not agree or fresh["outcomes"] != expected or fresh["exit"] != int(case == "small"):
        raise RuntimeError(f"{shape}/{case}: unexpected verification result")
    for run, hits in [(cached, CASES[case]), (fresh, "")]:
        if run["reused"] != list(hits.upper()) or run["solver_calls"] != 2 * (3 - len(hits)):
            raise RuntimeError(f"{shape}/{case}: unexpected reuse or solver call count")


def main():
    if sys.platform != "linux":
        sys.exit("This benchmark uses Linux wait4 RSS accounting.")
    shapes = ("wide", "deep", "diamond")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--shape", choices=shapes, help="run just one graph")
    parser.add_argument("--timeout-ms", type=int, default=5000, help="per-query budget")
    parser.add_argument("--and-chain", action="store_true", help="use AND interiors for stress testing")
    options = parser.parse_args()
    if options.timeout_ms <= 0:
        parser.error("--timeout-ms must be positive")
    print(json.dumps({
        "binary_sha256": hashlib.sha256(CLI.read_bytes()).hexdigest(),
        "platform": platform.platform(),
        "python": platform.python_version(),
        "cpus_in_affinity": len(os.sched_getaffinity(0)),
        "nodes": 4096,
        "timeout_ms": options.timeout_ms,
        "and_chain": options.and_chain,
    }), flush=True)
    for shape in ([options.shape] if options.shape else shapes):
        with tempfile.TemporaryDirectory() as directory:
            for case in CASES:
                benchmark(Path(directory), shape, case, options)


if __name__ == "__main__":
    main()
