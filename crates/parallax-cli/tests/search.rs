//! Bounded search is a diagnostic. Keep its witness directly replayable.

use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn command(mode: &str, model: &str, system: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/recovery"))
        .env("PATH", "")
        .args([mode, "--spec", "spec.json", "--model", model, "--system"])
        .arg(system);
    cmd
}

fn search(model: &str, depth: &str) -> Command {
    let mut cmd = command("search", model, Path::new("system.json"));
    cmd.args(["--alphabet", "alphabet.json", "--depth", depth]);
    cmd
}

fn run_json(cmd: &mut Command, exit: i32) -> Value {
    let run = cmd.args(["--format", "json"]).output().unwrap();
    assert_eq!(run.status.code(), Some(exit), "{run:?}");
    let result: Value = serde_json::from_slice(&run.stdout).unwrap();
    assert_eq!(result["release_authority"], false);
    result
}

#[test]
fn shortest_duplicate_payment_replays_verbatim_without_a_solver() {
    let report = run_json(&mut search("unsafe.json", "3"), 0);
    assert_eq!(report["target"], "bounded_search");
    assert_eq!(report["version"], 1);
    assert_eq!(report["status"], "found");
    assert_eq!(report["exit_code"], 0);
    assert_eq!(report["depth"], 3);
    assert_eq!(report["alphabet_size"], 4);
    assert_eq!(report["histories_planned"], 85);
    // Reset, all 1- and 2-event words, then 000, 001, 002, 003, 010, 011.
    assert_eq!(report["histories_checked"], 27);
    assert_eq!(
        report["history"],
        json!({
            "constants": {"amount": "40"},
            "events": [{"action":"0"}, {"action":"1"}, {"action":"1"}]
        })
    );
    let trace = &report["trace"];
    assert_eq!(trace["required_violations"], 1);
    assert_eq!(trace["steps"][2]["violated"], json!(["REC-04"]));
    for i in [1, 2] {
        assert_eq!(trace["steps"][i]["evaluation"]["outputs"]["credit"], "40");
    }

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("witness.json");
    fs::write(&path, serde_json::to_vec(&report["history"]).unwrap()).unwrap();
    let mut replay = command("trace", "unsafe.json", Path::new("system.json"));
    replay.arg("--history").arg(path);
    assert_eq!(&run_json(&mut replay, 0), trace);
}

#[test]
fn exhaustion_counts_reset_and_cannot_rule_out_a_longer_failure() {
    for (model, depth, count) in [
        ("correct.json", 3, 85),
        ("unsafe.json", 2, 21),
        ("unsafe.json", 0, 1),
    ] {
        let report = run_json(&mut search(model, &depth.to_string()), 0);
        assert_eq!(report["status"], "exhausted");
        assert_eq!(report["exit_code"], 0);
        assert_eq!(report["depth"], depth);
        assert_eq!(report["alphabet_size"], 4);
        assert_eq!(report["histories_checked"], count);
        assert_eq!(report["histories_planned"], count);
        assert!(report["history"].is_null());
        assert!(report["trace"].is_null());
    }
}

#[test]
fn false_and_undefined_invariants_at_reset_have_distinct_outcomes() {
    let mut system: Value =
        serde_json::from_str(include_str!("../../../examples/recovery/system.json")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("system.json");
    let undefined = json!({"eq":[{"sub":[{"u64":0},{"u64":1}]},{"u64":0}]});
    for (invariant, status, result, exit) in [
        (json!({"bool":false}), "found", json!(false), 0),
        (undefined, "incomplete", Value::Null, 2),
    ] {
        system["invariant"] = invariant;
        system["approved"] = json!(false);
        fs::write(&path, serde_json::to_vec(&system).unwrap()).unwrap();
        let mut cmd = command("search", "correct.json", &path);
        cmd.args(["--alphabet", "alphabet.json", "--depth", "1"]);
        let report = run_json(&mut cmd, exit);
        assert_eq!(report["status"], status);
        assert_eq!(report["exit_code"], exit);
        assert_eq!(report["histories_checked"], 1);
        assert_eq!(report["history"]["events"], json!([]));
        assert_eq!(report["trace"]["initial_invariant"], result);
        assert_eq!(report["trace"]["steps"], json!([]));
    }
}

#[test]
fn default_output_identifies_the_violated_claim() {
    let run = search("unsafe.json", "3").output().unwrap();
    assert!(run.status.success(), "{run:?}");
    let text = String::from_utf8(run.stdout).unwrap();
    assert!(text.to_lowercase().contains("found"), "{text}");
    assert!(text.contains("REC-04"), "{text}");
    assert!(text.contains("no release authority"), "{text}");
}

#[test]
fn reject_invalid_bounds_and_alphabets_separately_from_io_errors() {
    for (alphabet, depth, exit) in [
        ("alphabet.json", "17", 2),
        ("alphabet.json", "6", 2),
        ("system.json", "1", 2),
        ("missing.json", "1", 3),
    ] {
        let run = command("search", "correct.json", Path::new("system.json"))
            .args(["--alphabet", alphabet, "--depth", depth])
            .output()
            .unwrap();
        assert_eq!(run.status.code(), Some(exit), "{run:?}");
        assert!(!run.stderr.is_empty(), "{run:?}");
    }
}
