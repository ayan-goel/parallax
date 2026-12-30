#!/usr/bin/env python3
"""Measure prerequisite checks versus caller reuse on synthetic typed call graphs."""

import argparse
from collections import Counter, defaultdict
import copy
import json
import math
import os
from pathlib import Path
import platform
from statistics import median
import sys
import tempfile

from benchmark_finance import CLI, ROOT, digest, emit, launch


FIXTURE = ROOT / "examples/graph/payment.json"
SHA256 = "f76fa0acae0c93c50e45d68706ecdbbc8737f13ec5a80ffa862e4068ea05049b"
SIZES = (4, 8, 16)
CASES = ("cold", "warm", "rewrite", "rewire", "broken")
STAGES = ("callee", "precondition", "caller")


def workload(original, size, case):
    """Keep reviewed claims fixed. Grow the chain feeding both sides of the diamond."""
    graph = json.loads(original)
    calls = graph["calls"]
    sites = {call["name"]: call for call in calls}
    cap = sites["capped"]
    previous = "gross"
    for i in range(size - 4):
        extra = copy.deepcopy(cap)
        extra.update(name=f"stage{i}", arguments=[previous])
        calls.append(extra)
        previous = extra["name"]
    cap["arguments"] = [previous]
    if case == "rewrite":
        for call in calls:
            if call["contract"]["id"] == "CAP":
                binding = call["implementation"]["bindings"][0]
                binding["value"] = {"add": [binding["value"], {"u64": 0}]}
    elif case == "rewire":
        sites["combined"]["arguments"].reverse()
    elif case == "broken":
        sites["merchant"]["implementation"]["bindings"][0]["value"] = {"u64": 0}

    # A contract ID alone would conflate repeated sites and their two proofs.
    expected = {}
    for call in calls:
        for stage in STAGES[:2]:
            key = f"{call['name']}/{stage}/{call['contract']['id']}"
            fault = case == "broken" and key == "merchant/callee/MERCHANT"
            expected[key] = "refuted" if fault else "proven"
    for claim in graph["requirements"]:
        expected[f"caller/{claim['id']}"] = "not_run" if case == "broken" else "proven"
    return json.dumps(graph, sort_keys=True, separators=(",", ":")).encode(), expected


def expected_origins(size):
    """In the expanded chain stage0 is the first CAP in dependency order."""
    if size == 4:
        return {}
    return {"capped": "stage0", **{f"stage{i}": "stage0" for i in range(1, size - 4)}}


def check_origins(report, size):
    expected = expected_origins(size)
    if report["version"] != 2 or report.get("callee_origins") != expected:
        return ["unexpected implementation origins"]
    proofs = {call["name"]: call["callee"] for call in report["calls"]}
    issues = []
    for site, origin in expected.items():
        if (origin not in proofs or proofs[origin]["decision"] != "pass"
                or proofs.get(site) != proofs[origin]):
            issues.append(f"missing or different shared proof at {site}")
    return issues


def inspect(report, row, timeout, fresh, shared=False):
    def record(prefix, stage, finding):
        key = f"{prefix}/{finding['id']}"
        if key in row["seen"] or key not in row["outcomes"]:
            issues.append(f"unexpected or duplicate {key}")
            return
        row["seen"].add(key)
        row["outcomes"][key] = finding["outcome"]
        if finding.get("reason"):
            row["reasons"][key] = finding["reason"]
        if not (finding["required"] and finding["approved"] and finding["revision"] == 1):
            issues.append(f"manifest drift at {key}")
        if stage == "blocked":
            return
        queries = finding["queries"]
        if stage == "caller":
            cache = finding["cache"]
            row["proof_keys"][key] = cache["key"]
            if cache["reused"]:
                row["hits"].append(key)
                queries = []  # Stored proof timings predate this invocation.
            if cache["solver_calls"] != len(queries):
                issues.append(f"caller query accounting at {key}")
        elif "cache" in finding:
            issues.append(f"cached prerequisite at {key}")
        # A copied result retains the source queries and elapsed times. Count
        # the proof once but keep every site in the per-claim coverage checks.
        if stage == "callee" and shared and prefix.partition("/")[0] in row["origins"]:
            return
        row["queries"][stage] += len(queries)
        row["query_ms"][stage] += sum(q["elapsed_ms"] for q in queries)

    def stage_report(prefix, stage, result):
        row["versions"].add((result["engine_version"], result["solver_version"]))
        if result["timeout_ms"] != timeout:
            issues.append("unexpected timeout")
        if stage != "caller" and ("cache" in result or len(result["results"]) != 1):
            issues.append(f"unexpected prerequisite at {prefix}")
        for finding in result["results"]:
            record(prefix, stage, finding)

    issues = row["issues"]
    row["decision"] = report["decision"]
    if (report["version"] != (2 if shared else 1) or report["target"] != "call_graph"
            or report["graph_sha256"] != row["graph_sha256"]
            or report["exit_code"] != row["exit"] or report["concrete_caller"] is not None):
        issues.append("report identity or exit")
    row["contracts_sha256"] = report["contracts_sha256"]
    for site in report["calls"]:
        row["ancestor_visits"] += len(site["dependencies"])
        for stage in STAGES[:2]:
            stage_report(f"{site['name']}/{stage}", stage, site[stage])
    caller = report["abstract_caller"]
    if caller is not None:
        stage_report("caller", "caller", caller)
        cache = caller["cache"]
        if (cache["forced_fresh"] != fresh or cache["reused"] != len(row["hits"])
                or cache["solver_calls"] != row["queries"]["caller"]):
            issues.append("caller cache mode or accounting")
    for finding in report["blocked"]:
        record("caller", "blocked", finding)


def run(path, sha, size, case, expected, timeout, fresh, shared=False):
    args = [str(CLI), "graph", "--graph", str(path), "--format", "json",
            "--cache-dir", str(path.parent / "store"), "--timeout-ms", str(timeout)]
    if fresh:
        args.append("--fresh")
    if shared:
        args.append("--share-callees")
    report, row = launch(args)
    row.update(issues=[], seen=set(), outcomes=dict.fromkeys(expected, "not_run"),
               reasons={}, queries=dict.fromkeys(STAGES, 0), query_ms=dict.fromkeys(STAGES, 0),
               hits=[], proof_keys={}, decision=None, ancestor_visits=0, versions=set(),
               graph_sha256=sha, contracts_sha256=None)
    try:
        if shared:
            row["origins"] = report["callee_origins"]
            row["issues"].extend(check_origins(report, size))
        inspect(report, row, timeout, fresh, shared)
    except (TypeError, KeyError, ValueError, AttributeError):
        row["issues"].append("unreadable or malformed report")
    row["missing"] = sorted(set(expected) - row.pop("seen"))
    row["versions"] = sorted(row["versions"], key=str)
    broken = case == "broken"
    eligible = not fresh and case in ("warm", "rewrite")
    row["eligible"] = ["caller/PAY-01", "caller/PAY-02"] if eligible else []
    k = size - 4
    checks = {
        "coverage": not row["missing"] and row["outcomes"] == expected,
        "decision": row["exit"] == int(broken) and row["decision"] == ("fail" if broken else "pass"),
        "dependencies": row["ancestor_visits"] == 5 + 4 * k + k * (k - 1) // 2,
        "versions": len(row["versions"]) == 1 and all(row["versions"][0]),
        "reuse": row["hits"] == row["eligible"] and len(row["proof_keys"]) == (0 if broken else 2),
        "queries": row["queries"] == {"callee": 8 if shared else 2 * size, "precondition": 2 * size,
                                     "caller": 0 if broken or eligible else 4},
    }
    row["issues"].extend(name for name, passed in checks.items() if not passed)
    return row


def summarize(rows, mismatches):
    invalid = sum(bool(row["issues"]) for row in rows)
    versions = {pair for row in rows for pair in row["versions"]}
    valid = not invalid and not mismatches and len(versions) == 1
    emit("summary", valid=valid, invocations=len(rows), unexpected=invalid,
         pairs=len(rows) // 2, disagreements=mismatches, versions=sorted(versions, key=str),
         missing=sum(len(r["missing"]) for r in rows),
         eligible=sum(len(r["eligible"]) for r in rows), hits=sum(len(r["hits"]) for r in rows),
         outcomes=Counter(v for r in rows for v in r["outcomes"].values()),
         queries={s: sum(r["queries"][s] for r in rows) for s in STAGES})
    if valid:
        return 0
    if mismatches or any(row["exit"] not in (0, 1, 2) for row in rows):
        return 3
    return 2


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sites", type=int, choices=SIZES, help="limit to one graph size")
    parser.add_argument("--timeout-ms", type=int, default=5000)
    parser.add_argument("--repetitions", type=int, default=1)
    options = parser.parse_args()
    if not sys.platform.startswith("linux"):
        parser.error("Linux wait4 RSS accounting required")
    if options.repetitions < 1 or not 0 < options.timeout_ms < 2**64:
        parser.error("positive repetitions and a positive u64 per-query timeout required")
    original = FIXTURE.read_bytes()
    if digest(original) != SHA256:
        parser.error("fixture drift, issue a new benchmark version")
    binary = digest(CLI.read_bytes())
    sizes = [options.sites] if options.sites else SIZES
    emit("environment", version=1, binary_sha256=binary, fixture_sha256=SHA256,
         platform=platform.platform(), cpus_in_affinity=len(os.sched_getaffinity(0)),
         python=platform.python_version(), sizes=sizes, cases=CASES, **vars(options))
    rows, mismatches = [], 0
    buckets = defaultdict(list)
    for size in sizes:
        for repetition in range(1, options.repetitions + 1):
            with tempfile.TemporaryDirectory() as directory:
                path = Path(directory) / "graph.json"
                for case in CASES:
                    data, expected = workload(original, size, case)
                    path.write_bytes(data)
                    cached, fresh = [run(path, digest(data), size, case, expected,
                                         options.timeout_ms, mode) for mode in (False, True)]
                    agree = all(cached[k] == fresh[k] for k in (
                        "decision", "exit", "outcomes", "missing", "proof_keys",
                        "contracts_sha256", "versions"))
                    mismatches += not agree
                    emit("pair", sites=size, case=case, repetition=repetition,
                         agree=agree, cached=cached, fresh=fresh)
                    rows.extend((cached, fresh))
                    for label, row in (("cached", cached), ("fresh", fresh)):
                        buckets[size, case, label].append(row)
    for (size, case, mode), samples in buckets.items():
        times = sorted(s["wall_ms"] for s in samples)
        emit("timing", sites=size, case=case, mode=mode, n=len(samples),
             median_ms=median(times), p95_ms=times[math.ceil(.95 * len(times)) - 1],
             peak_rss_kib=max(s["peak_rss_kib"] for s in samples))
    if digest(CLI.read_bytes()) != binary:
        emit("error", message="release binary changed during benchmark")
        return 3
    return summarize(rows, mismatches)


if __name__ == "__main__":
    sys.exit(main())
