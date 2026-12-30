"""Replay registered historical modules. Fetch is an explicit, separate step."""
import argparse
import hashlib
import json
from pathlib import Path
import sys
import time
from urllib.request import urlopen

from isolate import run

ROOT = Path(__file__).resolve().parent
CASES = json.loads((ROOT / "cases.json").read_text())
CONTROLS = json.loads((ROOT / "controls.json").read_text())
HASHES = json.loads((ROOT / "sha256.json").read_text())
COMPILER = ROOT / "../../app/node_modules/typescript/lib/typescript.js"
TS_DIGEST = "3ae902c92cc44dace175c0e69e13a4b0899f6983c6121d76b9ab8dd5795e7675"


def verify(data, expected):
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError("Source digest mismatch")
    return data.decode()


def sources(case, revision, cache, fetch=False):
    result = {}
    files = HASHES[revision].copy()
    for name, digest in CONTROLS.get(str(case["pr"]), {}).get("hashes", {}).items():
        if files.setdefault(name, digest) != digest:
            raise ValueError("Conflicting control digest")
    for name, digest in files.items():
        path = cache / revision / name
        if fetch and not path.exists():
            url = f"https://raw.githubusercontent.com/{case['repo']}/{revision}/{name}"
            with urlopen(url, timeout=15) as response:
                data = response.read(256 * 1024)
            verify(data, digest)
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        result[name] = verify(path.read_bytes(), digest)
    return result


def replay(script, compiler, case, modules):
    control = CONTROLS[str(case["pr"])]
    request = {
        "compiler": compiler, "fixture": case, "files": modules,
        "control": {k: control[k] for k in ("entry", "args", "path")},
    }
    response = json.loads(run(script, json.dumps(request).encode()))
    if json.dumps(response["neighboring"]) != json.dumps(control["expected"]):
        raise ValueError("Adjacent operation disagrees with control")
    outputs = response["results"]
    if not isinstance(outputs, list) or len(outputs) != len(case["inputs"]):
        raise ValueError("Wrong result count")
    for row in outputs:
        if set(row) not in ({"value"}, {"error", "message"}):
            raise ValueError("Invalid observation")
    return outputs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("--fetch", action="store_true", help="download and verify only")
    args = parser.parse_args()
    if args.fetch:
        for case in CASES:
            for key in ("base", "head"):
                sources(case, case[key], args.cache, fetch=True)
        return
    compiler = verify(COMPILER.read_bytes(), TS_DIGEST)
    script = (ROOT / "worker.mjs").read_text()
    results = []
    for case in CASES:
        record = {"repo": case["repo"], "pr": case["pr"]}
        for key in ("base", "head"):
            modules = sources(case, case[key], args.cache)
            if "gap" in case:
                record["gap"] = case["gap"]
                continue
            start = time.monotonic()
            record[key] = replay(script, compiler, case, modules)
            print(case["pr"], key, round(time.monotonic() - start, 3), file=sys.stderr)
        results.append(record)
    print(json.dumps({"version": 1, "observations": results}, indent=2))


if __name__ == "__main__":
    main()
