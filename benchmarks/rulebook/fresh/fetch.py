"""Materialize the frozen fresh sample as data. Offline verification by default."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import re
from urllib.parse import quote
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parent
PIN = "d8535b1def85be87cdf77cb61b75f5ba987264eb6e3e980fef461eee854eef54"


def load_inputs():
    data = (ROOT / "cases.json").read_bytes()
    if hashlib.sha256(data).hexdigest() != PIN:
        raise ValueError("The selected revisions or paths changed")
    cases = json.loads(data)
    manifest = json.loads((ROOT / "cache.json").read_text())
    changes = json.loads((ROOT / "files.json").read_text())
    for row, metadata in zip(cases, changes, strict=True):
        if any(row[k] != metadata[k] for k in ("repo", "pr")):
            raise ValueError("Metadata does not correspond to the frozen pair")
        if set(metadata["statuses"]) != set(row["paths"]):
            raise ValueError("Unexpected changed source list")
        for side, missing in (("base", "added"), ("head", "removed")):
            sha = row[side]
            record = manifest[sha]
            absent = {p for p, status in metadata["statuses"].items() if status == missing}
            if set(record["absent"]) != absent:
                raise ValueError("Missing source is unexplained")
            expected = set(row["paths"]) - absent
            if not expected.issubset(record["files"]):
                raise ValueError("A selected source lacks a digest")
            for path, digest in record["files"].items():
                if not re.fullmatch(r"[A-Za-z0-9_./@-]+\.[mc]?tsx?", path):
                    raise ValueError(f"Unexpected path {path}")
                if path.startswith("/") or ".." in Path(path).parts:
                    raise ValueError("Path outside source tree")
                yield (row["repo"], sha, path, digest)
            for path in absent:
                yield (row["repo"], sha, path, None)


def materialize(cache, fetch, task):
    repo, sha, name, expected = task
    path = cache / sha / name
    if expected is None:
        if path.exists():
            raise ValueError(f"Stale file at an intentionally absent path {path}")
        return 0
    download = fetch and not path.exists()
    if download:
        url = f"https://raw.githubusercontent.com/{repo}/{sha}/{quote(name, safe='/@')}"
        with urlopen(url, timeout=15) as response:
            data = response.read(512 * 1024)
    else:
        data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError(f"Digest mismatch at {path}")
    if download:
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as output:
            output.write(data)
    return 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("--fetch", action="store_true", help="download missing source files")
    args = parser.parse_args()
    tasks = list(load_inputs())
    with ThreadPoolExecutor(max_workers=4) as pool:
        count = sum(pool.map(lambda task: materialize(args.cache, args.fetch, task), tasks))
    print(f"{count} verified files, {len(tasks) - count} expected absences")


if __name__ == "__main__":
    main()
