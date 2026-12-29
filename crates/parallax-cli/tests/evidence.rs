//! Replay evidence saved by the real CLI. A successful audit can confirm a failure.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn command(name: &str, model: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fees"))
        .args([name, "--spec", "spec.json", "--model", model]);
    cmd
}

fn replay(file: &Path, model: &str) -> Command {
    let mut cmd = command("replay-evidence", model);
    cmd.arg("--report").arg(file);
    cmd
}

fn json_output(cmd: &mut Command, expected: i32) -> Value {
    let run = cmd.args(["--format", "json"]).output().unwrap();
    let output: Value = serde_json::from_slice(&run.stdout)
        .unwrap_or_else(|e| panic!("{e} · {}", String::from_utf8_lossy(&run.stderr)));
    assert_eq!(run.status.code(), Some(expected), "{output}");
    assert_eq!(output["exit_code"], expected);
    output
}

fn consistent(result: &Value, decision: &str) {
    assert_eq!(result["saved_decision"], decision);
    assert_eq!(result["release_authority"], false);
    assert_eq!(result["spec_matches"], true);
    assert_eq!(result["model_matches"], true);
    for check in ["integrity", "witnesses", "solver_agreement"] {
        assert_eq!(result[check], "passed");
    }
    assert_eq!(result["certificate"], "unavailable");
    assert_eq!(result["queries_replayed"], 10);
}

#[test]
fn successful_audit_preserves_the_saved_refutation_in_both_formats() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("threshold.json");
    let model = "threshold.json";
    let saved = json_output(&mut command("verify", model), 1);
    assert_eq!(saved["version"], 1);
    assert_eq!(saved["results"][0]["outcome"], "refuted");
    fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
    consistent(&json_output(&mut replay(&path, model), 0), "fail");

    let run = replay(&path, model).output().unwrap();
    assert!(run.status.success());
    let text = String::from_utf8(run.stdout).unwrap();
    for expected in [
        "consistent (exit 0)",
        "no release authority",
        "Saved decision  fail",
        "Assignments and witnesses  passed",
        "Solver agreement  passed",
        "10 queries replayed",
        "Independent certificate check  unavailable",
    ] {
        assert!(text.contains(expected), "{text}");
    }
}

#[test]
fn replay_rechecks_every_reused_proof_with_the_original_budget() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cached.json");
    let model = "correct.json";
    let verify = || {
        json_output(
            command("verify", model)
                .args(["--timeout-ms", "6000", "--cache-dir"])
                .arg(dir.path().join("cache")),
            0,
        )
    };
    assert_eq!(verify()["cache"]["reused"], 0);
    let saved = verify();
    assert_eq!(saved["version"], 2);
    assert_eq!(saved["cache"]["reused"], 5);
    // Reports may exceed the 1 MiB input limit. Trailing JSON whitespace
    // keeps this check independent of solver output size.
    let mut bytes = serde_json::to_vec(&saved).unwrap();
    if bytes.len() <= 1024 * 1024 {
        bytes.resize(1024 * 1024 + 1, b' ');
    }
    fs::write(&path, bytes).unwrap();
    let mismatch = json_output(&mut replay(&path, model), 2);
    assert_eq!(mismatch["queries_replayed"], 0);
    let audit = json_output(replay(&path, model).args(["--timeout-ms", "6000"]), 0);
    consistent(&audit, "pass");
}

#[test]
fn changed_inputs_and_modified_or_truncated_evidence_abort_replay() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("report.json");
    let model = "correct.json";
    let mut saved = json_output(&mut command("verify", model), 0);
    fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
    let changed = json_output(&mut replay(&path, "threshold.json"), 2);
    assert_eq!(changed["spec_matches"], true);
    assert_eq!(changed["model_matches"], false);
    assert_eq!(changed["queries_replayed"], 0);
    let mut spec = include_bytes!("../../../examples/fees/spec.json").to_vec();
    spec.push(b'\n');
    fs::write(dir.path().join("spec.json"), spec).unwrap();
    let original = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fees/correct.json");
    let changed = json_output(
        replay(&path, original.to_str().unwrap()).current_dir(dir.path()),
        2,
    );
    assert_eq!(changed["spec_matches"], false);
    assert_eq!(changed["model_matches"], true);
    assert_eq!(changed["queries_replayed"], 0);
    let missing_solver = json_output(replay(&path, model).env("PATH", ""), 3);
    assert_eq!(missing_solver["release_authority"], false);
    assert!(missing_solver["diagnostic"].is_string());

    let mut truncated = serde_json::to_vec(&saved).unwrap();
    truncated.pop();
    saved["results"][0]["queries"][0]["suffix"] = json!("(check-sat)");
    for bytes in [truncated, serde_json::to_vec(&saved).unwrap()] {
        fs::write(&path, bytes).unwrap();
        let rejected = json_output(&mut replay(&path, model), 2);
        assert_eq!(rejected["integrity"], "failed");
        assert_eq!(rejected["queries_replayed"], 0);
        assert_eq!(rejected["release_authority"], false);
    }
}

#[test]
fn missing_or_oversized_reports_are_file_errors() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("report.json");
    let run = || replay(&path, "correct.json").output().unwrap();
    let missing = run();
    assert_eq!(missing.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("report.json"));
    fs::File::create(&path)
        .unwrap()
        .set_len(16 * 1024 * 1024 + 1)
        .unwrap();
    let large = run();
    assert_eq!(large.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&large.stderr).contains("exceeds 16777216 bytes"));
}
