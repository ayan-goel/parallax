//! Recorded drafts and offline diagnostics have no release authority.
use serde_json::{json, Value};
use std::{path::Path, process::Command};

fn command(name: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"))
        .arg(name);
    cmd
}

fn diagnostic(cmd: &mut Command, exit: i32) -> Value {
    let run = cmd.output().unwrap();
    assert_eq!(
        run.status.code(),
        Some(exit),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let report: Value = serde_json::from_slice(&run.stdout).unwrap();
    assert_eq!(report["version"], 1);
    assert_eq!(report["release_authority"], false);
    report
}

#[test]
fn inspect_without_a_compiler_solver_or_provider() {
    let mut cmd = command("inspect-rust");
    cmd.env("PATH", "")
        .args(["--spec", "fees/spec.json", "--source", "fees/after.rs"]);
    let report = diagnostic(&mut cmd, 0);
    assert_eq!(report["target"], "restricted_rust_inspection");
    assert_eq!(report["function"], "fee_cents");
    assert_eq!(report["thresholds"][0]["line"], 2);
    assert_eq!(
        report["thresholds"][0]["boundaries"],
        json!([99999999, 100000000, 100000001])
    );
    assert_eq!(report["mutations"], json!([]));
}

fn draft(recording: &Path) -> Command {
    let mut cmd = command("draft");
    cmd.env("PATH", "")
        .args(["--context", "agents/context.txt", "--recorded"])
        .arg(recording)
        .args(["--critique", "agents/critic.json"]);
    cmd
}

#[test]
fn offline_draft_keeps_criticism_separate_and_rejects_copied_approval() {
    let report = diagnostic(&mut draft(Path::new("agents/draft.json")), 0);
    assert_eq!(report["provider"], "recorded");
    assert_eq!(report["status"], "draft");
    assert_eq!(report["critique"]["status"], "draft");
    assert!(!report["critique"]["findings"]
        .as_array()
        .unwrap()
        .is_empty());
    let mut proposal = report["proposal"].clone();
    let claims = proposal["spec"]["requirements"].as_array_mut().unwrap();
    assert_eq!(claims.len(), 2);
    assert!(claims.iter().all(|claim| claim["approved"] == false));

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("proposal.json");
    assert_eq!(draft(&file).output().unwrap().status.code(), Some(3));
    claims[0]["approved"] = json!(true);
    std::fs::write(&file, serde_json::to_vec(&proposal).unwrap()).unwrap();
    assert_eq!(draft(&file).output().unwrap().status.code(), Some(2));
}

#[test]
fn split_checks_coverage_and_retains_the_original_decision() {
    for (model, exit) in [("fees/correct.json", 0), ("fees/threshold.json", 1)] {
        let report = diagnostic(
            command("check-split").args([
                "--spec",
                "fees/spec.json",
                "--model",
                model,
                "--plan",
                "agents/split.json",
            ]),
            exit,
        );
        assert_eq!(report["target"], "case_split");
        assert_eq!(report["exit_code"], exit);
        assert_eq!(report["original"]["exit_code"], exit);
        assert_eq!(report["original"]["results"].as_array().unwrap().len(), 5);
        let coverage = &report["obligations"]["results"][0];
        assert_eq!(coverage["id"], "SPLIT-COVERAGE");
        assert_eq!(coverage["outcome"], "proven");
        assert_eq!(coverage["approved"], false);
    }
}

#[test]
fn repair_replays_the_original_threshold_violation_without_editing_the_spec() {
    let report = diagnostic(
        command("check-repair").args([
            "--spec",
            "fees/spec.json",
            "--model",
            "fees/threshold.json",
            "--replacement",
            "fees/correct.json",
        ]),
        0,
    );
    assert_eq!(report["target"], "model_repair");
    assert_eq!(report["original"]["decision"], "fail");
    assert_eq!(report["replacement"]["decision"], "pass");
    assert_eq!(
        report["original"]["spec_sha256"],
        report["replacement"]["spec_sha256"]
    );
    let diagnosis = &report["diagnoses"][0];
    assert_eq!(diagnosis["id"], "FEE-01");
    assert_eq!(diagnosis["inputs"]["monthly_volume"], "100000000");
    assert_eq!(diagnosis["repaired"], true);
}

#[test]
fn hints_are_checked_against_the_exact_attempt_and_cannot_change_the_target() {
    for (model, id, reply, exit) in [
        ("correct", "FEE-04", "plan", 0),
        ("threshold", "FEE-01", "repair", 0),
        ("correct", "FEE-01", "plan", 2),
        ("threshold", "FEE-01", "plan", 2),
    ] {
        let report = diagnostic(
            command("advise").args([
                "--spec",
                "fees/spec.json",
                "--model",
                &format!("fees/{model}.json"),
                "--id",
                id,
                "--recorded",
                &format!("agents/{reply}-advice.json"),
            ]),
            exit,
        );
        assert_eq!(report["exit_code"], exit);
        if exit == 0 {
            assert_eq!(report["check"]["original"], report["original"]);
            assert_eq!(report["check"]["exit_code"], 0);
        } else {
            assert!(report["check"].is_null());
            assert_eq!(report["original"]["results"].as_array().unwrap().len(), 5);
        }
    }
}
