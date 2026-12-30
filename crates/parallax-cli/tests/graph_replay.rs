use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[test]
fn graph_replay_binds_the_original_graph_and_every_stage() {
    let dir = tempfile::tempdir().unwrap();
    let report = dir.path().join("saved.json");
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/graph/payment.json");
    let graph = |name: &str| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
        cmd.arg(name).arg("--graph").arg(&path).arg("--refine");
        cmd
    };
    let original = graph("graph").args(["--format", "json"]).output().unwrap();
    assert!(original.status.success());
    fs::write(&report, original.stdout).unwrap();
    let mut audit = graph("replay-evidence");
    audit.arg("--report").arg(&report);
    let text = audit.output().unwrap();
    assert!(
        text.status.success(),
        "{}",
        String::from_utf8_lossy(&text.stderr)
    );
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains("no release authority"));
    assert!(text.contains("capped.precondition"));
    let data = audit.args(["--format", "json"]).output().unwrap();
    let result: Value = serde_json::from_slice(&data.stdout).unwrap();
    assert_eq!(result["exit_code"], 0);
    assert_eq!(result["stages"].as_array().unwrap().len(), 9);
    assert_eq!(result["release_authority"], false);
    for bad in [
        vec!["--spec", "s"],
        vec!["--contract", "c", "--caller", "f", "--callee", "i"],
        vec!["--model", "m"],
    ] {
        let out = graph("replay-evidence")
            .arg("--report")
            .arg(&report)
            .args(bad)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
    }
}
