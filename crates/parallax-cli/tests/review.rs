use serde_json::Value;
use std::{path::Path, process::Command};

fn cli(command: &str, spec: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fees"))
        .args([command, "--spec", spec, "--format", "json"]);
    cmd
}

fn run(cmd: &mut Command, exit: i32) -> Value {
    let output = cmd.output().unwrap();
    assert_eq!(output.status.code(), Some(exit), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn copied_approval_cannot_hide_the_threshold_bug_under_review() {
    // The deliberately weakened fixture would be green if treated as a new trusted root.
    let mut cmd = cli("verify", "weakened.json");
    cmd.args(["--model", "threshold.json"]);
    assert_eq!(run(&mut cmd, 0)["decision"], "pass");
    let guarded = run(cmd.args(["--baseline-spec", "spec.json"]), 2);
    assert!(guarded["verification"].is_null());
    let claim = &guarded["review"]["claims"][0];
    assert_eq!(claim["approval_retained"], false);
    let loss = claim["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["purpose"] == "lost_coverage")
        .unwrap();
    assert_eq!(loss["witness"]["inputs"]["monthly_volume"], "100000000");
    assert_eq!(loss["witness"]["inputs"]["enterprise"], "true");
}

#[test]
fn prior_approval_allows_either_model_outcome() {
    for (model, exit) in [("correct.json", 0), ("threshold.json", 1)] {
        let result = run(
            cli("verify", "spec.json").args(["--model", model, "--baseline-spec", "spec.json"]),
            exit,
        );
        assert_eq!(result["review"]["exit_code"], 0);
        assert_eq!(result["verification"]["exit_code"], exit);
    }
}

#[test]
fn review_cannot_confuse_missing_solver_with_a_successful_review() {
    let mut cmd = cli("review-spec", "weakened.json");
    cmd.args(["--baseline-spec", "spec.json"]);
    assert_eq!(run(&mut cmd, 2)["target"], "spec_review");
    assert_eq!(run(cmd.env("PATH", ""), 3)["exit_code"], 3);
}
