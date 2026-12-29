use serde_json::Value;
use std::{path::Path, process::Command};

fn command(name: &str, model: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"))
        .arg(name)
        .args(["--spec", "fees/spec.json", "--model", model]);
    cmd
}

#[test]
fn independent_review_binds_the_actual_verified_files() {
    let identity = command("approval-identity", "fees/correct.json")
        .env("PATH", "")
        .output()
        .unwrap();
    assert!(identity.status.success());
    let ids: Value = serde_json::from_slice(&identity.stdout).unwrap();
    assert_eq!(ids["release_authority"], false);
    let run = command("verify", "fees/correct.json")
        .args([
            "--approval-record",
            "agents/approval.json",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let report: Value = serde_json::from_slice(&run.stdout).unwrap();
    assert_eq!(report["approval"]["source_sha256"], ids["source_sha256"]);
    assert_eq!(
        report["approval"]["spec_sha256"],
        report["verification"]["spec_sha256"]
    );
    assert_eq!(
        report["approval"]["source_sha256"],
        report["verification"]["model_sha256"]
    );
    assert_eq!(
        report["approval"]["requirements"].as_array().unwrap().len(),
        5
    );
    assert_eq!(report["verification"]["decision"], "pass");
}

#[test]
fn changed_source_stops_before_solver_or_store() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("unused");
    let run = command("verify", "fees/threshold.json")
        .env("PATH", "")
        .args([
            "--approval-record",
            "agents/approval.json",
            "--format",
            "json",
            "--cache-dir",
        ])
        .arg(&cache)
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(2));
    let report: Value = serde_json::from_slice(&run.stdout).unwrap();
    assert_eq!(report["exit_code"], 2);
    assert!(report["verification"].is_null());
    assert!(report["diagnostic"].as_str().unwrap().contains("digest"));
    assert!(!cache.exists());
}
