"""Run the synthetic merchant fee review locally and retain its evidence on request."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory


ROOT = Path(__file__).resolve().parents[1]
CLI = ROOT / "target/release/parallax"
SPEC = "examples/fees/spec.json"
WEAKER = "examples/fees/weakened.json"
BASE = "examples/fees/before.rs"
FAULT = "examples/fees/threshold.rs"
FIX = "examples/fees/after.rs"
REPLY = "examples/agents/rust-advice.json"


def require(ok, reason):
    # A walkthrough must still reject missing evidence under python -O.
    if not ok:
        raise ValueError(reason)


def require_claims(rows, failed):
    expected = [(f"FEE-{i:02}", 1, True, True, "refuted" if i == 1 and failed else "proven")
                for i in range(1, 6)]
    observed = [(r["id"], r["revision"], r["approved"], r["required"], r["outcome"]) for r in rows]
    require(observed == expected, "unexpected fee claims or outcomes")


def require_identity(receipt, commit, path, data):
    require((receipt["commit"], receipt["path"], receipt["sha256"]) ==
            (commit, path, sha256(data).hexdigest()), f"input mismatch for {path}")


def require_policy_audit(report):
    checked = report["review"]
    require(report["target"] == "git_spec_review_replay" and checked["saved_exit_code"] == 2
            and checked["exit_code"] == 0 and checked["release_authority"] is False
            and checked["queries_replayed"] == 3 and checked["witnesses_checked"] == 1
            and checked["solver_agreement"] == "passed", "policy rejection did not replay")


def require_timeline(report):
    require(report["first_failure"] == {"revision": "boundary", "ids": ["FEE-01"]},
            "unexpected first failure")
    require([(r["revision"], r["change"]) for r in report["entries"]] ==
            [("boundary", "baseline"), ("corrected", "fix")], "unexpected revision sequence")
    require(report["entries"][1]["resolved"] == ["FEE-01"], "unexpected resolution")


def git(*args):
    # Only fixed demo paths in the local object database are eligible.
    env = {"PATH": os.environ["PATH"], "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": "",
           "GIT_NO_LAZY_FETCH": "1", "GIT_ALLOW_PROTOCOL": "", "GIT_OPTIONAL_LOCKS": "0"}
    return subprocess.check_output(["git", "--no-replace-objects", *args],
                                   cwd=ROOT, env=env, timeout=10)


def demo(work):
    commit = git("rev-parse", "--verify", "HEAD^{commit}").decode("ascii").strip()
    files = {}
    for path in (SPEC, WEAKER, BASE, FAULT, FIX, REPLY):
        file = work / Path(path).name
        file.write_bytes(git("cat-file", "blob", f"{commit}:{path}"))
        files[path] = file

    def run(filename, expected, *args):
        # Never execute a command or use a filename taken from a report.
        result = subprocess.run([CLI, *args], cwd=ROOT, stdout=subprocess.PIPE, timeout=180)
        (work / filename).write_bytes(result.stdout)
        require(result.returncode == expected, f"{filename} exited {result.returncode}")
        doc = json.loads(result.stdout)
        if args[0] == "inspect-rust":
            require(doc["target"] == "restricted_rust_inspection" and doc["version"] == 3,
                    "expected point inspection")
        else:
            require(doc["exit_code"] == expected, f"{filename} exit mismatch")
        if args[0] != "revisions" or "--audit" in args:
            require(doc["release_authority"] is False, "diagnostic cannot authorize release")
        return doc

    selectors = ["--base", commit, "--candidate", commit]
    review = ["review-spec", *selectors, "--baseline-spec", SPEC, "--spec", WEAKER, "--format", "json"]
    policy = run("policy.json", 2, *review)
    require_policy_audit(run("policy-audit.json", 0, *review, "--audit", work / "policy.json"))
    for key, path in (("base", SPEC), ("candidate", WEAKER)):
        require_identity(policy[key], commit, path, files[path].read_bytes())
    claim = policy["review"]["claims"][0]
    loss, = [c for c in claim["checks"] if c["purpose"] == "lost_coverage"]
    point = loss["witness"]["inputs"]
    require(claim["id"] == "FEE-01" and not claim["approval_retained"]
            and point["monthly_volume"] == "100000000" and point["enterprise"] == "true",
            "missing policy boundary")
    print("1  Policy review found lost coverage for enterprise merchants at $1,000,000.")

    def revision(label, path, failed):
        args = ["revisions", *selectors, "--spec", SPEC, "--path", BASE,
                "--candidate-path", path, "--ci"]
        envelope = run(f"{label}.json", int(failed), *args)
        report = envelope["report"]
        for key, source in (("spec", SPEC), ("base", BASE), ("candidate", path)):
            require_identity(report[key], commit, source, files[source].read_bytes())
        require(report["spec"] == policy["base"], "source policy differs from reviewed baseline")
        require_claims(report["comparison"]["results"], failed)
        audit = run(f"{label}-audit.json", 0, *args, "--audit", work / f"{label}.json")
        require(audit["saved_decision"] == ("fail" if failed else "pass")
                and audit["ci_matches"] and audit["inputs_match"], "Git audit failed")
        plain = work / f"{label}-source.json"
        plain.write_text(json.dumps(report["comparison"]), encoding="utf-8")
        receipt = run(f"{label}-receipt.json", 0, "history", "archive", "--dir", work / "history",
                      "--revision", label, "--spec", files[SPEC], "--base", files[BASE],
                      "--candidate", files[path], "--report", plain)
        require(receipt["published"], "source snapshot was not published")
        return report["comparison"]

    initial = revision("boundary", FAULT, True)
    witness, = [r for r in initial["replays"] if r["purpose"] == "violation"]
    require(witness["id"] == "FEE-01" and witness["inputs"]["monthly_volume"] == "100000000"
            and witness["inputs"]["enterprise"] == "true"
            and witness["expected"] == witness["observed"]
            and witness["observed"][0] != witness["observed"][1], "missing compiled violation")
    inspection = run("path.json", 0, "inspect-rust", "--source", files[FAULT],
                     "--spec", files[SPEC], "--inputs", json.dumps(witness["inputs"]))
    require(inspection["point"]["threshold_results"] == [True]
            and inspection["point"]["output"] == str(witness["observed"][1]), "path mismatch")
    old, new = witness["observed"]
    print(f"2  FEE-01 failed on {witness['inputs']['amount']} cents. Compiled fees were {old} and {new} cents.")

    advice = ["advise-rust", "--spec", files[SPEC], "--base", files[BASE],
              "--candidate", files[FAULT], "--id", "FEE-01", "--recorded", files[REPLY]]
    suggestion = run("advice.json", 0, *advice)
    for field in ("spec_sha256", "base", "candidate"):
        require(suggestion["original"][field] == initial[field], "advisor input identity drift")
    require_claims(suggestion["original"]["results"], True)
    require_claims(suggestion["replacement"]["results"], False)
    require(suggestion["edit"]["previous"] == ">=" and suggestion["edit"]["operator"] == ">"
            and suggestion["witnesses"][0]["resolved"], "unexpected suggested change")
    replay = run("advice-audit.json", 0, *advice, "--audit", work / "advice.json")
    require(replay["witnesses_replayed"] == 1 and replay["saved_exit_code"] == 0, "advice audit failed")
    print("3  The recorded >= to > edit passed all five checks. Its compiled replay agreed.")

    # The actual corrected file differs in comments from the in-memory edit.
    # Its own verification and audit are necessary regardless of the suggestion.
    revision("corrected", FIX, False)
    timeline = run("timeline.json", 0, "history", "replay", "--dir", work / "history",
                   "--include-source", "--revision", "boundary", "--revision", "corrected")
    require_timeline(timeline)
    print("4  The committed correction passed. History confirmed the fix for FEE-01.")
    print(f"Checked synthetic paths at commit {commit}. No release authority.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, help="new private directory for reports and inputs")
    args = parser.parse_args()
    if args.out:
        if args.out.exists() or args.out.is_symlink():
            parser.error("--out requires a new directory")
        args.out.mkdir(mode=0o700)
        demo(args.out.resolve())
    else:
        with TemporaryDirectory() as directory:
            demo(Path(directory))


if __name__ == "__main__":
    main()
