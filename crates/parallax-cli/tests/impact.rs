use serde_json::{json, Value};
use std::{path::Path, process::Command};

fn impact() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fees"))
        .args([
            "impact",
            "--spec",
            "spec.json",
            "--before",
            "correct.json",
            "--after",
            "threshold.json",
        ]);
    cmd
}

#[test]
fn fresh_comparison_reports_the_regression_and_all_twenty_queries() {
    let run = impact().args(["--format", "json"]).output().unwrap();
    assert!(run.status.success(), "{run:?}");
    let data: Value = serde_json::from_slice(&run.stdout).unwrap();
    assert_eq!(data["before"]["decision"], "pass");
    assert_eq!(data["after"]["decision"], "fail");
    assert_eq!(data["before_solver_calls"], 10);
    assert_eq!(data["after_solver_calls"], 10);
    let candidates: Vec<_> = data["claims"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["action"] == "reuse_candidate")
        .map(|v| &v["id"])
        .collect();
    assert_eq!(json!(candidates), json!(["FEE-03"]));
    let human = impact().output().unwrap();
    let text = String::from_utf8(human.stdout).unwrap();
    for phrase in [
        "Impact only",
        "Pass → Fail",
        "FEE-01",
        "Refuted",
        "model.eligible",
        "ReuseCandidate",
    ] {
        assert!(text.contains(phrase), "{text}");
    }
}

#[test]
fn missing_solver_and_exhausted_budget_remain_visible() {
    let no_solver = impact().env("PATH", "").output().unwrap();
    assert_eq!(no_solver.status.code(), Some(3));
    let budget = impact()
        .args(["--format", "json", "--timeout-ms", "0"])
        .output()
        .unwrap();
    assert_eq!(budget.status.code(), Some(2));
    let data: Value = serde_json::from_slice(&budget.stdout).unwrap();
    assert_eq!(data["after_solver_calls"], 0);
    assert_eq!(data["before_solver_calls"], 0);
}
