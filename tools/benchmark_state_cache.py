#!/usr/bin/env python3
"""Compare complete induction outcomes with isolated fresh and reusable evidence."""
import argparse
from collections import defaultdict
import math
import os
from pathlib import Path
import platform
from statistics import median
import tempfile

from benchmark_finance import CLI, digest, emit, freeze, launch, load_corpus

MODES = ("ordinary", "cached", "forced")


def measure(case, mode, store, timeout, repetition):
    root = case["path"].parent
    args = [str(CLI), "induct", "--spec", str(root / "spec.json"), "--system",
            str(root / "system.json"), "--model", str(case["path"]),
            "--format", "json", "--timeout-ms", str(timeout)]
    if mode != "ordinary":
        args.extend(["--cache-dir", str(store)])
        if mode == "forced":
            args.append("--fresh")
    record, row = launch(args)
    report = record.get("report", {})
    claims = report.get("results", [])
    ids = case["ids"]
    version = 1 if mode == "ordinary" else 2
    outcomes = {c["id"]: c["outcome"] for c in claims}
    expected = {key: "refuted" if key in case["refuted"] else "proven" for key in ids}
    witnesses = [c["id"] for c in claims if c.get("witness") is not None]
    hits = [c["id"] for c in claims if c.get("cache", {}).get("reused")]
    cache = report.get("cache")
    calls = (sum(len(c["queries"]) for c in claims) if timeout else 0) if cache is None else cache["solver_calls"]
    issues = []
    if ([c["id"] for c in claims] != ids or outcomes != expected or witnesses != case["refuted"]
            or not all(c["approved"] and c["required"] and c["revision"] == 1 for c in claims)):
        issues.append("manifest, outcome or witness mismatch")
    if (record.get("target") != "state_invariant" or record.get("version") != version
            or report.get("version") != version or report.get("timeout_ms") != timeout
            or record.get("original_spec_sha256") != case["inputs"]["spec"]
            or record.get("system_sha256") != case["inputs"]["system"]
            or report.get("model_sha256") != case["sha256"] or not report.get("spec_sha256")):
        issues.append("input identity or format")
    if (row["exit"] != int(bool(case["refuted"])) or record.get("exit_code") != row["exit"]
            or report.get("exit_code") != row["exit"]
            or report.get("decision") != ("fail" if case["refuted"] else "pass")):
        issues.append("decision")
    if ((cache is None) != (mode == "ordinary")
            or (cache is not None and (cache["forced_fresh"] != (mode == "forced")
                or cache["reused"] != len(hits) or cache["fresh"] + len(hits) != len(ids)))
            or (hits and (mode != "cached" or case["name"] == "baseline"))
            or any(outcomes[key] != "proven" for key in hits)
            or calls != 2 * (len(ids) - len(hits))):
        issues.append("cache or query accounting")
    row.update(case=case["label"], repetition=repetition, mode=mode, split=case["split"],
               phase="cold" if case["name"] == "baseline" else "changed",
               decision=report.get("decision"), expanded=report.get("spec_sha256"),
               engine=report.get("engine_version"), solver=report.get("solver_version"),
               outcomes=outcomes, hits=hits, calls=calls, issues=issues)
    return row


def agree(triple):
    # A matching decision alone could hide a different failed requirement.
    return (set(triple) == set(MODES) and all(
        triple[k][field] == triple["ordinary"][field] for k in MODES
        for field in ("case", "repetition", "outcomes", "decision", "exit", "expanded", "engine", "solver")))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repetitions", type=int, default=3)
    parser.add_argument("--timeout-ms", type=int, default=5000)
    parser.add_argument("--include-held-out", action="store_true")
    options = parser.parse_args()
    if platform.system() != "Linux" or options.repetitions < 1 or options.timeout_ms < 0:
        parser.error("requires Linux, positive repetitions and nonnegative query budget")
    corpus, corpus_id = load_corpus(2)
    binary = digest(CLI.read_bytes())
    emit("environment", version=1, corpus=corpus_id, binary=binary, platform=platform.platform(),
         python=platform.python_version(), cpus=len(os.sched_getaffinity(0)), **vars(options))
    groups = defaultdict(list)
    unexpected = disagreements = comparisons = 0
    versions = set()
    with tempfile.TemporaryDirectory() as tmp:
        for family, suite in corpus["families"].items():
            if family == "fees" or (suite["split"] == "held_out" and not options.include_held_out):
                continue
            root = Path(tmp) / family
            cases = freeze(family, suite, root)
            for i in range(options.repetitions):
                # Keep the same change sequence in independent stores. Rotate
                # order so the same mode does not always pay startup costs first.
                order = MODES[i % 3:] + MODES[:i % 3]
                for case in cases:
                    triple = {}
                    for mode in order:
                        row = measure(case, mode, root / f"{mode}-{i}", options.timeout_ms, i)
                        triple[mode] = row
                        emit("run", **row)
                        versions.add((row["engine"], row["solver"]))
                        unexpected += bool(row["issues"])
                        groups[row["phase"], mode].append(row)
                    comparisons += 1
                    disagreements += not agree(triple)
    for (phase, mode), rows in sorted(groups.items()):
        times = sorted(r["wall_ms"] for r in rows)
        emit("timing", phase=phase, mode=mode, count=len(rows), median_ms=median(times),
             p95_ms=times[math.ceil(.95 * len(times)) - 1],
             peak_rss_kib=max(r["peak_rss_kib"] for r in rows),
             claims=sum(len(r["outcomes"]) for r in rows), hits=sum(len(r["hits"]) for r in rows),
             calls=sum(r["calls"] for r in rows))
    stable = digest(CLI.read_bytes()) == binary
    valid = (stable and comparisons > 0 and not unexpected and not disagreements
             and len(versions) == 1 and all(next(iter(versions))))
    emit("summary", comparisons=comparisons, unexpected=unexpected, disagreements=disagreements,
         versions=sorted(versions, key=str), stable_binary=stable, valid=valid)
    return 0 if valid else 2


if __name__ == "__main__":
    raise SystemExit(main())
