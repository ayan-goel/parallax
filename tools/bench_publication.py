#!/usr/bin/env python3
"""Compare serial and competing local proof publications under two capacity limits."""

from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
from threading import Barrier
from time import perf_counter_ns

from benchmark_cache import CLI, OUTPUTS, ref, specification


ENTRY_LIMIT = 4096
BYTE_LIMIT = 64 * 1024 * 1024
CASES = ("cold", "spec")  # Only the revision of B changes.


def emit(**fields):
    print(json.dumps(fields), flush=True)


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def seed(store, pressure, proof_names):
    """Give maintenance aged private files. These are never proof inputs."""
    store.mkdir(mode=0o700)
    if pressure == "entries":
        sizes = [1] * (ENTRY_LIMIT - 1)
    else:
        sizes = [1024] * 8 + [1024 * 1024] * 63
        sizes.append(BYTE_LIMIT - sum(sizes) - 1)
    files = {f"{i:064x}.json": size for i, size in enumerate(sizes)}
    require(files.keys().isdisjoint(proof_names), "placeholder collision")
    for name, size in files.items():
        path = store / name
        with path.open("xb") as f:
            os.fchmod(f.fileno(), 0o600)
            f.truncate(size)
        # Tie all ages to exercise the documented filename tiebreak.
        os.utime(path, (946684800, 946684800))
    return files


def verify(root, case, store, fresh, barrier=None):
    spec, model = root / (case + ".json"), root / "model.json"
    args = [CLI, "verify", "--spec", spec, "--model", model, "--cache-dir", store,
            "--timeout-ms", "5000", "--format", "json"]
    if fresh:
        args.append("--fresh")
    if barrier:
        barrier.wait(timeout=10)
    start = perf_counter_ns()
    proc = subprocess.run(args, stdout=subprocess.PIPE, timeout=60)
    end = perf_counter_ns()
    report = json.loads(proc.stdout)
    results = report["results"]
    actual = [(r["id"], r["revision"], r["outcome"]) for r in results]
    expected = [(c["id"], c["revision"], "proven") for c in specification(case)["requirements"]]
    if proc.returncode != 0:
        emit(event="failed", store=store.name, case=case, fresh=fresh,
             exit=proc.returncode, decision=report["decision"], outcomes=actual)
        sys.exit(2 if proc.returncode == 2 else 1)
    require(report["version"] == 2 and report["decision"] == "pass"
            and report["exit_code"] == 0 and actual == expected, "unexpected verification")
    require(report["spec_sha256"] == digest(spec) and report["model_sha256"] == digest(model)
            and report["timeout_ms"] == 5000, "input or budget mismatch")
    cache = report["cache"]
    require(cache["forced_fresh"] == fresh and cache["solver_calls"] == (6 if fresh else 0)
            and cache["reused"] == (0 if fresh else 3), "unexpected hit or query count")
    for result in results:
        entry = result["cache"]
        require(entry["reused"] == (not fresh) and entry["solver_calls"] == (2 if fresh else 0),
                "unexpected per-claim reuse")
    signature = {
        "engine": report["engine_version"], "solver": report["solver_version"],
        "outcomes": actual, "keys": [r["cache"]["key"] for r in results],
    }
    return signature, start, end, report


def check_origins(writes, reads, serial):
    """Match each hit to an actual forced writer for the same key and inputs."""
    candidates = {}
    latest = {}
    require(len(writes) == len(reads) == len(CASES), "missing writer or reader")
    for case, report in zip(CASES, writes):
        identity = (report["spec_sha256"], report["model_sha256"])
        for row in report["results"]:
            cache = row["cache"]
            key = cache["key"]
            require((cache["origin_spec_sha256"], cache["origin_model_sha256"]) == identity,
                    "writer attributes fresh work to different inputs")
            candidates[key, identity] = (case, cache["smt_prefix"], row["queries"])
            latest[key] = case
    origins = {}
    for report in reads:
        for row in report["results"]:
            cache = row["cache"]
            key = cache["key"]
            identity = (cache["origin_spec_sha256"], cache["origin_model_sha256"])
            producer = candidates.get((key, identity))
            require(producer is not None, "hit claims an unknown origin")
            case, prefix, queries = producer
            require(prefix == cache["smt_prefix"] and queries == row["queries"],
                    "hit differs from its writer's queries")
            require(not serial or latest[key] == case, "stale origin after replacement")
            require(origins.setdefault(key, case) == case, "inconsistent origins across readers")
    require(origins.keys() == latest.keys(), "missing origin for a published key")
    return origins


def writers(root, store, concurrent):
    # A common launch barrier cannot establish overlap inside the store lock.
    if not concurrent:
        return [verify(root, case, store, True) for case in CASES]
    barrier = Barrier(len(CASES))
    with ThreadPoolExecutor(max_workers=len(CASES)) as pool:
        jobs = [pool.submit(verify, root, case, store, True, barrier) for case in CASES]
        return [job.result() for job in jobs]


def inventory(store, placeholders, proof_names):
    sizes = {p.name: p.stat().st_size for p in store.iterdir()}
    require(sizes.keys() - placeholders.keys() == proof_names, "missing proof or unexpected file")
    proof_bytes = sum(sizes[name] for name in proof_names)
    expected = placeholders.copy()
    total = sum(expected.values()) + proof_bytes
    victims = []
    for name in sorted(placeholders):
        if len(expected) + len(proof_names) <= ENTRY_LIMIT and total <= BYTE_LIMIT:
            break
        victims.append(name)
        total -= expected.pop(name)
    retained = {n: s for n, s in sizes.items() if n not in proof_names}
    require(retained == expected and 0 < len(victims) < len(placeholders),
            "eviction differs from the minimum filename-ordered prefix")
    return {
        "initial_placeholders": len(placeholders), "initial_bytes": sum(placeholders.values()),
        "evicted": len(victims), "evicted_bytes": sum(placeholders[n] for n in victims),
        "retained_placeholders": len(retained), "proof_entries": len(proof_names),
        "proof_bytes": proof_bytes, "final_entries": len(sizes), "final_bytes": total,
    }


def sweep(root):
    model = {"version": 1, "bindings": [{"name": n, "value": ref("flag")} for n in OUTPUTS]}
    (root / "model.json").write_text(json.dumps(model), encoding="ascii")
    references = []
    for case in CASES:
        (root / (case + ".json")).write_text(json.dumps(specification(case)), encoding="ascii")
        references.append(verify(root, case, root / ("fresh-" + case), True)[0])
    first, second = (r["keys"] for r in references)
    names = {k + ".json" for k in first + second}
    require(len(names) == 4 and first[::2] == second[::2] and first[1] != second[1],
            "expected four unique proof keys with shared A and C")
    emit(event="references", cases=CASES, fresh=references, queries=12)
    for pressure in ("entries", "bytes"):
        for mode in ("serial", "concurrent"):
            store = root / (pressure + "-" + mode)
            files = seed(store, pressure, names)
            runs = writers(root, store, mode == "concurrent")
            require([r[0] for r in runs] == references, "writers disagree with fresh checks")
            counts = inventory(store, files, names)
            warm = [verify(root, case, store, False) for case in CASES]
            require([r[0] for r in warm] == references, "warm reads disagree with fresh checks")
            origins = check_origins([r[3] for r in runs], [r[3] for r in warm], mode == "serial")
            wall = max(r[2] for r in runs) - min(r[1] for r in runs)
            emit(event="sample", pressure=pressure, mode=mode, **counts, fresh_agreement=True,
                 queries=12, warm_hits=6, origins=origins, claim_comparisons=12, writer_span_ms=round(wall / 1e6, 2),
                 writer_ms=[round((end - start) / 1e6, 2) for _, start, end, _ in runs])
            # Query times in the proof envelope can have different digit counts.
            # Check exact byte accounting per run, compare the victims across runs.
            if mode == "serial":
                baseline = counts["evicted"]
            else:
                require(counts["evicted"] == baseline, "evictions differ between schedules")


def main():
    if os.name != "posix":
        sys.exit("This benchmark requires Unix directory locking.")
    binary = digest(CLI)
    emit(event="environment", version=1, binary_sha256=binary, platform=platform.platform(),
         python=platform.python_version(), timeout_ms=5000, entry_limit=ENTRY_LIMIT,
         byte_limit=BYTE_LIMIT, planned_invocations=18)
    with tempfile.TemporaryDirectory() as directory:
        sweep(Path(directory))
    require(binary == digest(CLI), "release binary changed during the sweep")
    emit(event="summary", invocations=18, queries=60, warm_hits=24, claim_comparisons=48)


if __name__ == "__main__":
    main()
