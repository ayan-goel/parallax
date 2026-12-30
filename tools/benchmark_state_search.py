#!/usr/bin/env python3
"""Compare two release CLIs on the same finite histories, including unresolved runs."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import statistics
import tempfile
import time


def workload(work, include_provider_gap=False):
    cases = [
        ("full", "interleaving", "correct", "competing", 4, "exhausted", 341),
        ("capacity", "interleaving", "stale", "competing", 4, "found", 113),
        ("retry", "interleaving", "stale", "conflict", 4, "found", 113),
        ("safe_send", "recovery", "correct", "alphabet", 3, "exhausted", 85),
        ("double_send", "recovery", "unsafe", "alphabet", 3, "found", 27),
        ("undefined", "refunds", "correct", "history", 2, "incomplete", 2),
    ]
    if include_provider_gap:
        cases.extend([
            ("final_lookup", "provider-gap", "reconcile", "alphabet", 5, "exhausted", 1365),
            ("always_retry", "provider-gap", "retry", "alphabet", 5, "found", 115),
            ("always_skip", "provider-gap", "skip", "alphabet", 5, "found", 35),
        ])
    for case, fixture, model, alphabet, depth, status, count in cases:
        path = Path("examples") / fixture
        model_path = path / f"{model}.json"
        if case == "undefined":
            data = json.loads(model_path.read_bytes())
            binding = next(b for b in data["bindings"] if b["name"] == "next_balance")
            binding["value"] = {"div": [{"ref": "paid"}, 0]}
            model_path = work / "undefined.json"
            model_path.write_text(json.dumps(data))
        yield case, [
            "search", "--depth", str(depth), "--format", "json",
            "--spec", path / "spec.json", "--system", path / "system.json",
            "--model", model_path, "--alphabet", path / f"{alphabet}.json",
        ], status, count


def run(binary, args, status, count):
    command = [str(binary), *map(str, args)]
    # Wait for this CLI alone, avoiding cumulative child RSS and blocked pipes.
    with tempfile.TemporaryFile() as output:
        actions = [(os.POSIX_SPAWN_DUP2, output.fileno(), 1)]
        start = time.perf_counter_ns()
        pid = os.posix_spawn(command[0], command, os.environ, file_actions=actions)
        _, result, usage = os.wait4(pid, 0)
        elapsed = (time.perf_counter_ns() - start) / 1e6
        output.seek(0)
        raw = output.read()
    code = os.waitstatus_to_exitcode(result)
    if code != (2 if status == "incomplete" else 0):
        raise SystemExit(f"unexpected exit {code}")
    doc = json.loads(raw)
    if (doc["status"] != status or doc["exit_code"] != code
            or doc["release_authority"] is not False or doc["histories_checked"] != count):
        raise SystemExit("unexpected search outcome")
    return raw, elapsed, usage.ru_maxrss


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--candidate", type=Path, default=Path("target/release/parallax"))
    parser.add_argument("--repetitions", type=int, default=6)
    parser.add_argument("--include-provider-gap", action="store_true",
                        help="v2 workload adds final lookup and two blind recovery policies")
    options = parser.parse_args()
    if platform.system() != "Linux":
        parser.error("Linux wait4 RSS accounting required")
    if options.repetitions < 1:
        parser.error("expected positive repetitions")
    binaries = {"baseline": options.baseline.resolve(), "candidate": options.candidate.resolve()}
    identities = {k: hashlib.sha256(v.read_bytes()).hexdigest() for k, v in binaries.items()}
    if identities["candidate"] == identities["baseline"]:
        parser.error("expected distinct binaries")
    print(json.dumps({"version": 2 if options.include_provider_gap else 1, "platform": platform.platform(),
                      "python": platform.python_version(), "cpus": len(os.sched_getaffinity(0)),
                      "sha256": identities, "repetitions": options.repetitions}))
    with tempfile.TemporaryDirectory() as tmp:
        for case, args, status, count in workload(Path(tmp), options.include_provider_gap):
            times = {name: [] for name in binaries}
            peak = {name: 0 for name in binaries}
            reference = None
            for repetition in range(options.repetitions):
                order = list(binaries)
                if repetition % 2:
                    order.reverse()
                for key in order:
                    report, elapsed, rss = run(binaries[key], args, status, count)
                    if reference is not None and reference != report:
                        raise SystemExit(f"report mismatch in {case} at repetition {repetition + 1}")
                    reference = report
                    times[key].append(elapsed)
                    peak[key] = max(rss, peak[key])
            rank = math.ceil(options.repetitions * 0.95) - 1
            print(json.dumps({"case": case, "status": status, "histories_checked": count,
                              "report_sha256": hashlib.sha256(reference).hexdigest(),
                              "wall_ms": times, "peak_rss_kib": peak,
                              "p95_ms": {k: sorted(v)[rank] for k, v in times.items()},
                              "median_ms": {
                                  k: statistics.median(v) for k, v in times.items()}}))


if __name__ == "__main__":
    main()
