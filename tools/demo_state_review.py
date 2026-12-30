"""Reproduce the synthetic receipt-retirement regression and check a recorded repair."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from demo_fee_review import CLI, ROOT, git, require, require_identity


FAMILY = "examples/receipt-retirement"
IDS = [f"RET-{i:02}" for i in range(1, 10)] + ["IND-BASE", "IND-STEP"]
FAILED = ["IND-STEP", "RET-05"]


def check_claims(rows, failed):
    expected = [(name, 1, True, True, "refuted" if failed and name in FAILED else "proven")
                for name in IDS]
    observed = [(r["id"], r["revision"], r["approved"], r["required"], r["outcome"]) for r in rows]
    require(observed == expected, "missing or changed receipt claim")


def check_payments(result, history):
    # A correct final balance does not identify when the customer was credited.
    def credits(side):
        return [r["evaluation"]["outputs"]["credit"] for r in result[side]["steps"]]

    require(result["replacement_failure"] is None, "replacement failed on the supplied history")
    if history == "backlog":
        require(result["status"] == "original_only_failed" and
                result["first_difference"] == result["original_failure"] == 5 and
                result["first_output_changes"] == {
                    "next_receipt": {"event": 5, "before": "false", "after": "true"},
                    "credit": {"event": 6, "before": "40", "after": "0"}},
                "expected premature retirement followed by a second payment")
        require(credits("original") == ["0", "0", "40", "0", "0", "40", "0"] and
                credits("replacement") == ["0", "0", "40", "0", "0", "0", "0"],
                "incorrect payment sequence")
    else:
        require(history == "open" and result["status"] == "neither_failed" and
                result["first_difference"] is None and
                credits("original") == credits("replacement") == ["0", "40", "0", "0", "0", "0", "0"],
                "edit changed a valid retry")


def check_journal(model):
    # The synthetic contract reserves the persistent journal for observation.
    # Output agreement cannot rule out a redundant read of the journal.
    for binding in model["bindings"]:
        pending = [binding["value"]]
        while pending:
            item = pending.pop()
            if isinstance(item, dict):
                name = item.get("ref")
                require(name != "next_issued" and (name != "issued" or binding["name"] == "next_issued"),
                        "payment or cleanup reads the independent journal")
                pending.extend(item.values())
            elif isinstance(item, list):
                pending.extend(item)


def check_history(report):
    require(report["first_failure"] == {"revision": "early", "ids": FAILED},
            "unexpected first failure")
    entries = report["entries"]
    require([(e["revision"], e["change"]) for e in entries] ==
            [("original", "baseline"), ("early", "regression"), ("corrected", "fix")],
            "history is incomplete or incomparable")
    require(entries[1]["new_failures"] == entries[2]["resolved"] == FAILED,
            "repair must resolve both original failures")


def demo(work, recording):
    commit = git("rev-parse", "--verify", "HEAD^{commit}").decode("ascii").strip()
    sources = {name: f"{FAMILY}/{name}.json" for name in
               ("spec", "system", "safe", "closed-only", "backlog", "open")}
    files = {name: work / f"{name}.json" for name in sources}
    for name, path in sources.items():
        files[name].write_bytes(git("cat-file", "blob", f"{commit}:{path}"))

    def run(label, code, *args):
        # File names and argument lists are fixed here. No provider response
        # or saved report supplies a command, path, timeout or approval.
        result = subprocess.run([CLI, *args], cwd=ROOT, stdout=subprocess.PIPE, timeout=180)
        (work / f"{label}.json").write_bytes(result.stdout)
        require(result.returncode == code, f"{label} exited {result.returncode}")
        doc = json.loads(result.stdout)
        require(doc["exit_code"] == code, f"{label} exit mismatch")
        if args[0] != "induct":
            require(doc["release_authority"] is False, "diagnostic cannot authorize release")
        return doc

    refs = ["--base", commit, "--candidate", commit, "--format", "json"]
    policy = ["--spec", sources["spec"], "--system", sources["system"]]
    review = run("policy", 0, "review-spec", *refs, *policy,
                 "--baseline-spec", sources["spec"], "--baseline-system", sources["system"])
    require(review["review"]["approval_retained"], "committed policy changed")
    impact = run("impact", 0, "impact", *refs, *policy, "--before", sources["safe"],
                 "--after", sources["closed-only"])
    for name in ("spec", "system"):
        require(review["base"][name] == review["candidate"][name] == impact[name],
                "review and impact use different policy objects")
        require_identity(impact[name], commit, sources[name], files[name].read_bytes())
    for side, name in [("before", "safe"), ("after", "closed-only")]:
        require_identity(impact[side], commit, sources[name], files[name].read_bytes())
        check_claims(impact["impact"][side]["results"], side == "after")
    changed = sorted(c["id"] for c in impact["impact"]["claims"] if c["action"] == "rerun")
    require(changed == FAILED, "unexpected affected claims")
    print("1  Premature cleanup breaks RET-05 and IND-STEP under the same policy.")

    inputs = ["--spec", files["spec"], "--system", files["system"]]
    reply = work / "reply.json"
    if recording is None:
        # Serialize with integer precision even for the maximum u64 queue count.
        reply.write_text(json.dumps({"explanation": "Require closure and an empty queue.",
                                     "hints": [], "plan": None,
                                     "replacement": json.loads(files["safe"].read_bytes())}))
    else:
        with recording.open("rb") as f:
            raw = f.read(65537)
        require(len(raw) <= 65536, "recorded response exceeds 64 KiB")
        reply.write_bytes(raw)
    args = ["advise", *inputs, "--model", files["closed-only"], "--id", "IND-STEP",
            "--recorded", reply]
    suggestion = run("suggestion", 0, *args)
    require(suggestion["version"] == 2 and suggestion["check"]["binding"] == "clear" and
            suggestion["original"]["model_sha256"] == impact["after"]["sha256"],
            "unexpected repair inputs or edit")
    check_claims(suggestion["original"]["results"], True)
    check_claims(suggestion["check"]["replacement"]["results"], False)
    require(sorted((r["id"], r["repaired"]) for r in suggestion["check"]["diagnoses"]) ==
            [(key, True) for key in FAILED], "an original violation survived")
    audit = run("suggestion-audit", 0, *args, "--audit", work / "suggestion.json")
    require(audit["saved_exit_code"] == 0 and
            audit["check"]["original"]["queries_replayed"] ==
            audit["check"]["follow_up"]["queries_replayed"] == 22, "repair audit incomplete")
    print("2  The recorded edit to clear passed all 11 claims. Replay checked 44 queries.")

    # Reverify the actual proposed model. Never replace it with the known
    # reference after checking an independently supplied recording.
    check_journal(suggestion["advice"]["replacement"])
    fixed = work / "corrected.json"
    fixed.write_text(json.dumps(suggestion["advice"]["replacement"], separators=(",", ":")))
    for name in ("backlog", "open"):
        result = run(f"trace-{name}", 0, "trace", *inputs, "--model", files["closed-only"],
                     "--replacement", fixed, "--history", files[name], "--format", "json")
        require(result["replacement"]["model_sha256"] == sha256(fixed.read_bytes()).hexdigest(),
                "trace replacement identity differs")
        check_payments(result, name)
    print("3  The receipt survived event 5. Event 6 paid zero. Both histories credited 40 cents once.")

    history = work / "history"
    timeline = ["history", "replay", "--include-state", "--dir", history]
    for label, model, failed in [("original", files["safe"], False),
                                 ("early", files["closed-only"], True), ("corrected", fixed, False)]:
        proof = run(f"proof-{label}", int(failed), "induct", *inputs, "--model", model,
                    "--cache-dir", work / "cache", "--format", "json")
        check_claims(proof["report"]["results"], failed)
        require(proof["report"]["model_sha256"] == sha256(model.read_bytes()).hexdigest(),
                "unexpected snapshot model")
        receipt = run(f"receipt-{label}", 0, "history", "archive", "--dir", history,
                      "--revision", label, *inputs, "--model", model,
                      "--report", work / f"proof-{label}.json")
        require(receipt["published"] and receipt["audit"]["model_audit"]["queries_replayed"] == 22,
                "snapshot must be rechecked independently of the store")
        timeline.extend(["--revision", label])
    check_history(run("timeline", 0, *timeline))
    print("4  Fresh history replay confirmed the regression and both resolutions.")
    print(f"Synthetic paths at {commit}. Local diagnostic only.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, help="new private directory for reports and inputs")
    parser.add_argument("--recorded", type=Path, help="an independent reply for this synthetic repair")
    args = parser.parse_args()
    if args.out:
        if args.out.exists() or args.out.is_symlink():
            parser.error("--out requires a new directory")
        args.out.mkdir(mode=0o700)
        demo(args.out.resolve(), args.recorded)
    else:
        with TemporaryDirectory() as directory:
            demo(Path(directory), args.recorded)


if __name__ == "__main__":
    main()
