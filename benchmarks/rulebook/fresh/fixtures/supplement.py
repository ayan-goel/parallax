"""Verify or download published examples and helpers as data only."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT.parent))
from fetch import load_inputs, materialize  # reuse the frozen sample's verifier


def inputs():
    frozen = list(load_inputs())
    original = {(repo, sha, name): digest for repo, sha, name, digest in frozen}
    cases = json.loads((ROOT.parent / "cases.json").read_text())
    fixtures = json.loads((ROOT / "examples.json").read_text())
    hashes = json.loads((ROOT / "sha256.json").read_text())
    counts = Counter()
    for case, group in zip(cases, fixtures, strict=True):
        if any(case[k] != group[k] for k in ("repo", "pr", "base", "head")):
            raise ValueError("Example group does not match the frozen sample")
        repo, head = case["repo"], case["head"]
        for example in group["examples"]:
            counts[example["kind"]] += 1
            if example["kind"] in ("test", "added-test"):
                prefix = f"https://github.com/{repo}/blob/{head}/"
                path = example["source"].removeprefix(prefix).split("#")[0]
                if path not in hashes[head] or path not in hashes[case["base"]]:
                    raise ValueError("Test source missing from one revision")
        for sha in (case["base"], head):
            for path, digest in hashes[sha].items():
                if not re.fullmatch(r"[A-Za-z0-9_./@-]+\.(ts|tsx|md)", path):
                    raise ValueError(f"Unexpected source type {path}")
                if path.startswith("/") or ".." in Path(path).parts:
                    raise ValueError("Path outside supplemental cache")
                if original.get((repo, sha, path), digest) != digest:
                    raise ValueError("Supplement conflicts with original sample")
                yield repo, sha, path, digest
    if counts != {"test": 23, "added-test": 3, "issue": 3, "example": 2, "derived": 5}:
        raise ValueError("Unexpected provenance counts")


def check_spans(cache):
    groups = json.loads((ROOT / "examples.json").read_text())
    for group in groups:
        for example in group["examples"]:
            if example["kind"] not in ("test", "added-test"):
                continue
            path, anchor = example["source"].split("/blob/" + group["head"] + "/")[1].split("#")
            start, *end = anchor.removeprefix("L").split("-L")
            first, last = int(start), int(end[0] if end else start)
            lines = (cache / group["head"] / path).read_text().splitlines()
            if not 1 <= first <= last <= len(lines):
                raise ValueError("Test line reference out of bounds")
            span = "\n".join(lines[first - 1:last])
            original = (cache / group["base"] / path).read_text()
            if (span in original) != (example["kind"] == "test"):
                raise ValueError("Test provenance disagrees with pinned sources")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("--fetch", action="store_true", help="download missing files")
    args = parser.parse_args()
    tasks = list(inputs())
    with ThreadPoolExecutor(max_workers=4) as pool:
        count = sum(pool.map(lambda task: materialize(args.cache, args.fetch, task), tasks))
    check_spans(args.cache)
    print(f"{count} verified supplemental files")


if __name__ == "__main__":
    main()
