"""Check reachability independently of the induction verdict for finance v2."""
from hashlib import sha256
import json


def require(condition, message):
    if not condition:
        raise ValueError(message)


def validate(doc, history, label):
    """Check the original failure and the correspondence of every retained step."""
    require(doc["version"] == 1 and doc["target"] == "trace_reduction"
            and doc["release_authority"] is False and doc["exit_code"] == 0, "invalid reduction")
    original = doc["original"]
    events = history["events"]
    steps = original["steps"]
    require(original["initial_invariant"] is True and original["stopped_reason"] is None
            and original["unresolved_required"] == 0
            and original["events_requested"] == len(steps) == len(events), "incomplete trace")
    first = None
    for i, step in enumerate(steps, 1):
        require(step["index"] == i and not step["unresolved"]
                and type(step["post_invariant"]) is bool, "missing step observations")
        if first is None and (step["violated"] or not step["post_invariant"]):
            first = i
    require(first == label["first"] == doc["failure_event"], "wrong first failure")
    kept = doc["kept_events"]
    if first is None:
        require(doc["status"] == "no_failure" and not kept and doc["history"] is None
                and doc["reduced"] is None, "unexpected reduced trace")
        return
    bad = steps[first - 1]
    require(bad["violated"] == label["violated"] and bad["post_invariant"] is label["invariant"],
            "wrong first failing observation")
    require(doc["status"] == "reproduced" and kept and kept == sorted(set(kept))
            and kept[0] >= 1 and kept[-1] == first, "incorrect retained positions")
    expected = {"constants": history["constants"], "events": [events[i - 1] for i in kept]}
    require(doc["history"] == expected, "wrong event subsequence")
    reduced = doc["reduced"]
    # A shortened run cannot inherit the old numbering, but all observations
    # and active requirements must be the same at each retained position.
    expected_steps = [dict(steps[old - 1], index=new) for new, old in enumerate(kept, 1)]
    require(reduced["events_requested"] == len(kept) and reduced["steps"] == expected_steps
            and reduced["stopped_reason"] is None and reduced["unresolved_required"] == 0,
            "retained observations differ")


def measure_trace(case, cli, launch):
    directory = case["path"].parent
    label = case["trace"]
    path = directory / (label["history"] + ".json")
    contents = path.read_bytes()
    history = json.loads(contents)
    if "edit" in label:
        edit = label["edit"]
        event = history["events"][edit["event"] - 1]
        require(event[edit["field"]] != edit["value"], "ineffective history edit")
        event[edit["field"]] = edit["value"]
        contents = json.dumps(history, sort_keys=True, separators=(",", ":")).encode()
        path = case["path"].with_suffix(".history.json")
        path.write_bytes(contents)
    args = [str(cli), "trace", "--reduce", "--format", "json", "--spec", str(directory / "spec.json"),
            "--system", str(directory / "system.json"), "--model", str(case["path"]), "--history", str(path)]
    doc, timing = launch(args)
    digest = sha256(contents).hexdigest()
    timing.update(history_sha256=digest, expected_event=label["first"], issues=[])
    try:
        require(timing["exit"] == 0, "trace execution failed")
        original = doc["original"]
        require(original["spec_sha256"] == case["inputs"]["spec"]
                and original["system_sha256"] == case["inputs"]["system"]
                and original["model_sha256"] == case["sha256"]
                and original["history_sha256"] == digest, "trace identity mismatch")
        validate(doc, history, label)
        timing.update(first=doc["failure_event"], events=len(history["events"]),
                      retained=doc["kept_events"], violated=label["violated"])
    except (TypeError, KeyError, IndexError, ValueError) as exc:
        timing["issues"].append(str(exc))
    return timing
