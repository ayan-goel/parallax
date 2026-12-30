//! Reproduce the original refinement policy and keep nested outcomes visible.
use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn fixture(command: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/contracts"))
        .args([
            command,
            "--contract",
            "contract.json",
            "--callee",
            "callee.json",
            "--caller",
            "exact.json",
        ]);
    cmd
}

#[test]
fn replay_a_refined_caller_preserves_the_abstract_failure() {
    let dir = tempfile::tempdir().unwrap();
    let report = dir.path().join("saved.json");
    let saved = fixture("compose")
        .args(["--refine", "--format", "json"])
        .output()
        .unwrap();
    assert!(saved.status.success());
    fs::write(&report, saved.stdout).unwrap();
    let mut replay = fixture("replay-evidence");
    replay.arg("--report").arg(&report);
    let no_refine = replay.output().unwrap();
    assert_eq!(no_refine.status.code(), Some(2));
    let text = replay.arg("--refine").output().unwrap();
    assert!(
        text.status.success(),
        "{}",
        String::from_utf8_lossy(&text.stderr)
    );
    let text = String::from_utf8(text.stdout).unwrap();
    for phrase in [
        "no release authority",
        "abstract_caller · saved decision fail",
        "concrete_caller · saved decision pass",
    ] {
        assert!(text.contains(phrase), "{text}");
    }
    let data = replay.args(["--format", "json"]).output().unwrap();
    let audit: Value = serde_json::from_slice(&data.stdout).unwrap();
    assert_eq!(audit["exit_code"], 0);
    assert_eq!(audit["saved_decision"], "pass");
    assert_eq!(audit["release_authority"], false);
    assert_eq!(audit["stages"].as_array().unwrap().len(), 4);
}

#[test]
fn incomplete_or_mixed_targets_are_rejected_before_opening_reports() {
    for extra in [
        &["--contract", "a", "--caller", "b"][..],
        &["--spec", "a", "--model", "b", "--refine"],
        &[
            "--spec",
            "a",
            "--model",
            "b",
            "--base",
            "c",
            "--candidate",
            "d",
        ],
        &["--base", "a", "--candidate", "b"],
        &[
            "--spec",
            "a",
            "--contract",
            "b",
            "--caller",
            "c",
            "--callee",
            "d",
        ],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_parallax"))
            .args(["replay-evidence", "--report", "missing"])
            .args(extra)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2), "{extra:?}");
    }
}
