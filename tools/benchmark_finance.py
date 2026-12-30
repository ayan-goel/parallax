#!/usr/bin/env python3
"""Check and time the synthetic finance corpus with a local release CLI."""

import argparse
from collections import Counter, defaultdict
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import random
from statistics import median
import sys
import tempfile
from time import perf_counter_ns

from finance_trace import measure_trace


ROOT = Path(__file__).resolve().parents[1]
CLI = ROOT / "target/release/parallax"
CORPUS = ROOT / "tools/finance-v1.json"
CORPUS_SHA256 = "c2de575e06887215fea9ac7fcc79b36f3912c51b336797bcc08d66bf71cbd1a9"


def emit(kind, **data):
    print(json.dumps({"kind": kind, **data}), flush=True)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def load_corpus(version):
    files = {
        1: (CORPUS, CORPUS_SHA256),
        2: (ROOT / "tools/finance-v2.json",
            "0538b1070dbea5c71e66bfdf4bce55cf14494c1798a7c49b88f974266b23ea1d"),
    }
    path, expected = files[version]
    raw = path.read_bytes()
    if digest(raw) != expected:
        sys.exit("corpus drift: issue a new benchmark version")
    return json.loads(raw), expected


def freeze(family, suite, directory):
    # Copy once. The verifier must see the same bytes we hashed.
    directory.mkdir()
    for name, expected in suite["sha256"].items():
        path = ROOT / "examples" / family / f"{name}.json"
        data = path.read_bytes()
        if digest(data) != expected:
            raise ValueError(f"fixture drift: {path}")
        (directory / f"{name}.json").write_bytes(data)
    spec = json.loads((directory / "spec.json").read_bytes())
    ids = [r["id"] for r in spec["requirements"]]
    if family != "fees":
        ids.extend(["IND-BASE", "IND-STEP"])
    for case in suite["cases"]:
        data = (directory / f"{case['model']}.json").read_bytes()
        if "replace" in case:
            model = json.loads(data)
            for name, value in case["replace"].items():
                binding, = [b for b in model["bindings"] if b["name"] == name]
                if binding["value"] == value:
                    raise ValueError(f"ineffective mutation: {name}")
                binding["value"] = value
            data = json.dumps(model, sort_keys=True, separators=(",", ":")).encode()
        candidate = directory / f"case-{case['name']}.json"
        candidate.write_bytes(data)
        case.update(path=candidate, sha256=digest(data), ids=ids, inputs=suite["sha256"],
                    label=f"{family}/{case['name']}", split=suite["split"])
    return suite["cases"]


def launch(args):
    # Include CLI startup, verification, report generation and store I/O.
    # wait4 isolates each child. Reading the JSON is outside the stopwatch.
    with tempfile.TemporaryFile() as output:
        actions = [(os.POSIX_SPAWN_DUP2, output.fileno(), 1)]
        start = perf_counter_ns()
        pid = os.posix_spawn(args[0], args, os.environ, file_actions=actions)
        _, status, usage = os.wait4(pid, 0)
        elapsed = perf_counter_ns() - start
        output.seek(0)
        try:
            result = json.load(output)
        except (ValueError, UnicodeError):
            result = {}
    return result, {
        "exit": os.waitstatus_to_exitcode(status),
        "wall_ms": round(elapsed / 1e6, 3),
        "peak_rss_kib": usage.ru_maxrss,
    }


def measure(case, mode, cache, timeout, repetition):
    directory = case["path"].parent
    induct = mode == "induct"
    args = [str(CLI), "induct" if induct else "verify", "--format", "json",
            "--spec", str(directory / "spec.json"), "--model", str(case["path"]),
            "--timeout-ms", str(timeout)]
    if induct:
        args.extend(["--system", str(directory / "system.json")])
    else:
        args.extend(["--cache-dir", str(cache)])
        if mode == "fresh":
            args.append("--fresh")
    wrapper, row = launch(args)
    report = wrapper.get("report", {}) if induct else wrapper
    results = report.get("results", [])
    ids = case["ids"]
    findings = {f["id"]: f for f in results}
    outcomes = {key: findings.get(key, {}).get("outcome", "not_run") for key in ids}
    missing = [key for key in ids if "outcome" not in findings.get(key, {})]
    expected = {key: "refuted" if key in case["refuted"] else "proven" for key in ids}
    witnesses = [f["id"] for f in results if f.get("witness") is not None]
    hits = [f["id"] for f in results if f.get("cache", {}).get("reused")]
    if induct:
        calls = sum(len(f["queries"]) for f in results) if results else None
    else:
        calls = report.get("cache", {}).get("solver_calls")
    status = report.get("decision")
    issues = []
    if [f["id"] for f in results] != ids or missing or not all(
            f["required"] and f["approved"] and f["revision"] == 1 for f in results):
        issues.append("manifest accounting")
    spec = wrapper.get("original_spec_sha256") if induct else report.get("spec_sha256")
    if (spec != case["inputs"]["spec"]
            or wrapper.get("system_sha256") != case["inputs"].get("system")
            or report.get("model_sha256") != case["sha256"]
            or report.get("timeout_ms") != timeout
            or wrapper.get("exit_code") != row["exit"]
            or report.get("exit_code") != row["exit"]):
        issues.append("identity or exit")
    if not induct and report.get("cache", {}).get("forced_fresh") != (mode == "fresh"):
        issues.append("verification mode")
    if outcomes != expected or witnesses != case["refuted"]:
        issues.append("outcomes or witnesses")
    if status != ("fail" if case["refuted"] else "pass") or row["exit"] != int(bool(case["refuted"])):
        issues.append("decision")
    eligible = {"warm": ids, "changed": ["FEE-03"]}.get(mode, [])
    if hits != eligible or calls != 2 * (len(ids) - len(hits)):
        issues.append("reuse or query count")
    row.update(
        case=case["label"], split=case["split"], mode=mode, repetition=repetition,
        model_sha256=case["sha256"], engine=report.get("engine_version"),
        solver=report.get("solver_version"), decision=status, solver_calls=calls,
        outcomes=outcomes, missing=missing, expected_refutations=case["refuted"],
        witnesses=witnesses, reused=hits, eligible=eligible, issues=issues,
        reasons={f["id"]: f["reason"] for f in results if f.get("reason")},
    )
    if "trace" in case:
        # Proof timing and query counts exclude the separate, solver-free run.
        row["trace"] = measure_trace(case, CLI, launch)
        if row["trace"]["issues"]:
            row["issues"].append("trace validation failed")
    return row


def sample(cases, directory, timeout, repetition):
    if directory.name != "fees":
        for case in cases:
            yield measure(case, "induct", None, timeout, repetition)
        return
    # Each repetition starts with a new proof store. Forced checks do not
    # bridge repetitions, and a changed threshold can only reuse FEE-03.
    cache = directory / f"cache-{repetition}"
    original, threshold = cases
    for case, mode in [(original, "cold"), (original, "warm"), (threshold, "changed")]:
        ordinary = measure(case, mode, cache, timeout, repetition)
        fresh = measure(case, "fresh", cache, timeout, repetition)
        fresh["paired_with"] = mode
        ordinary["agree"] = all(ordinary[k] == fresh[k] for k in (
            "outcomes", "decision", "exit", "engine", "solver"))
        if not ordinary["agree"]:
            ordinary["issues"].append("fresh disagreement")
        yield ordinary
        yield fresh


def summarize(rows, version=1, stable=True):
    groups = defaultdict(list)
    histogram = Counter(unknown=0, not_run=0)
    distinct = defaultdict(set)
    for row in rows:
        for key, outcome in row["outcomes"].items():
            distinct[row["case"], key].add(outcome)
        groups[row["case"], row["mode"]].append(row)
        histogram.update(row["outcomes"].values())
    for (name, mode), samples in sorted(groups.items()):
        times = sorted(r["wall_ms"] for r in samples)
        emit("timing", case=name, mode=mode, n=len(times), median_ms=median(times),
             p95_ms=times[math.ceil(0.95 * len(times)) - 1],
             peak_rss_kib=max(r["peak_rss_kib"] for r in samples))
    violations = {r["case"] for r in rows if r["expected_refutations"]}
    accepted = {r["case"] for r in rows if r["case"] in violations
                and (r["exit"] == 0 or r["decision"] == "pass")}
    failed = sum(bool(r["issues"]) for r in rows)
    pairs = [r for r in rows if "agree" in r]
    versions = {(r["engine"], r["solver"]) for r in rows}
    extra = {}
    if version == 2:
        traces = [r["trace"] for r in rows if "trace" in r]
        successful = [t for t in traces if not t["issues"]]
        extra = {
            "stable_binary": stable, "trace_invocations": len(traces),
            "trace_errors": len(traces) - len(successful),
            "reproduced_failures": sum(t["first"] is not None for t in successful),
            "trace_events": sum(t["events"] for t in successful),
            "retained_events": sum(len(t["retained"]) for t in successful),
        }
    valid = stable and not failed and not accepted and len(versions) == 1 and None not in next(iter(versions))
    emit("summary", cases=len({r["case"] for r in rows}), known_violations=len(violations),
         incorrectly_accepted=sorted(accepted), invocations=len(rows), unexpected_runs=failed,
         distinct_claims=len(distinct), always_proven=sum(s == {"proven"} for s in distinct.values()),
         claim_attempts=sum(histogram.values()), missing=sum(len(r["missing"]) for r in rows),
         outcomes=dict(histogram), solver_calls=sum(r["solver_calls"] or 0 for r in rows),
         runs_without_query_count=sum(r["solver_calls"] is None for r in rows),
         eligible_hits=sum(len(r["eligible"]) for r in rows),
         actual_hits=sum(len(r["reused"]) for r in rows),
         fresh_pairs=len(pairs), disagreements=sum(not r["agree"] for r in pairs),
         consistent_versions=len(versions) == 1, valid=valid, **extra)
    return 0 if valid else 2


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--corpus-version", type=int, choices=(1, 2), default=1,
                        help="v2 adds five state families and checks first failures from reset")
    parser.add_argument("--include-held-out", action="store_true", help="also run reservations")
    parser.add_argument("--repetitions", type=int, default=3)
    parser.add_argument("--timeout-ms", type=int, default=5000, help="per solver query")
    args = parser.parse_args()
    if sys.platform != "linux" or args.repetitions < 1 or args.timeout_ms < 1:
        parser.error("requires Linux, positive repetitions and positive query timeout")
    corpus, identity = load_corpus(args.corpus_version)
    binary = digest(CLI.read_bytes())
    rng = random.Random(corpus["seed"])
    with tempfile.TemporaryDirectory() as work:
        suites = {
            name: freeze(name, family, Path(work) / name)
            for name, family in corpus["families"].items()
            if args.include_held_out or family["split"] == "regression"
        }
        emit("environment", version=corpus["version"], corpus_sha256=identity,
             fixture_commit=corpus["source_commit"], binary_sha256=binary,
             seed=corpus["seed"], platform=platform.platform(), python=platform.python_version(),
             cpus_in_affinity=len(os.sched_getaffinity(0)), families=list(suites),
             include_held_out=args.include_held_out, repetitions=args.repetitions, timeout_ms=args.timeout_ms)
        rows = []
        for repetition in range(1, args.repetitions + 1):
            order = list(suites)
            rng.shuffle(order)
            for name in order:
                for row in sample(suites[name], Path(work) / name, args.timeout_ms, repetition):
                    emit("run", **row)
                    rows.append(row)
        stable = args.corpus_version == 1 or digest(CLI.read_bytes()) == binary
        return summarize(rows, args.corpus_version, stable)


if __name__ == "__main__":
    sys.exit(main())
