//! Event roles can change while every generated assertion stays identical.
//! Treat retention of ordinary claim approvals separately from system review.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

const SYSTEM: &str = include_str!("../../../examples/refunds/system.json");
const SPEC: &str = include_str!("../../../examples/refunds/spec.json");

fn setup() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in [
        ("old", SYSTEM),
        ("new", SYSTEM),
        ("base", SPEC),
        ("proposal", SPEC),
    ] {
        fs::write(dir.path().join(name), text).unwrap();
    }
    dir
}

fn command(d: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(d).args([
        "review-spec",
        "--baseline-spec",
        "base",
        "--spec",
        "proposal",
        "--baseline-system",
        "old",
        "--system",
        "new",
    ]);
    cmd
}

fn run(cmd: &mut Command, code: i32) -> Value {
    let out = cmd.args(["--format", "json"]).output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(code),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(report["exit_code"], code);
    assert_eq!(report["release_authority"], false);
    assert_eq!(report["version"], 1);
    report
}

fn replay(d: &Path, report: &Value, code: i32) -> Value {
    fs::write(d.join("saved"), report.to_string()).unwrap();
    let result = run(command(d).args(["--audit", "saved"]), code);
    assert_eq!(result["target"], "state_review_replay");
    result
}

#[test]
fn weaker_invariant_retains_no_approval_for_reset_or_step() {
    let dir = setup();
    let d = dir.path();
    let mut proposed: Value = serde_json::from_str(SYSTEM).unwrap();
    proposed["invariant"] = json!({"bool":true});
    fs::write(d.join("new"), proposed.to_string()).unwrap();
    let report = run(&mut command(d), 2);
    assert_eq!(report["target"], "state_review");
    assert_eq!(report["system_changes"], json!(["invariant"]));
    assert_eq!(report["approval_retained"], false);
    let rows = report["review"]["claims"].as_array().unwrap();
    assert_eq!(rows.len(), 9);
    assert!(rows[..7].iter().all(|r| r["approval_retained"] == true));
    for (i, id) in [(7, "IND-BASE"), (8, "IND-STEP")] {
        assert_eq!(rows[i]["id"], id);
        assert_eq!(rows[i]["approval_retained"], false);
        assert!(rows[i]["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["witness"].is_object()));
    }
    let audit = replay(d, &report, 0);
    assert_eq!(audit["saved_exit_code"], 2);
    assert_eq!(audit["review"]["queries_replayed"], 6);
    assert!(audit["review"]["witnesses_checked"].as_u64().unwrap() >= 2);
    let err = run(command(d).env("PATH", ""), 3);
    assert_eq!(err["approval_retained"], false);
    let zero = run(command(d).args(["--timeout-ms", "0"]), 2);
    assert_eq!(zero["approval_retained"], false);
}

#[test]
fn event_partition_changes_require_review_even_with_identical_expanded_claims() {
    let dir = setup();
    let d = dir.path();
    fs::write(d.join("new"), format!("{SYSTEM}\n")).unwrap();
    let same = run(command(d).env("PATH", ""), 0);
    assert_eq!(same["approval_retained"], true);
    assert_eq!(same["system_changes"], json!([]));
    assert_ne!(
        same["before"]["system_sha256"],
        same["after"]["system_sha256"]
    );
    let mut system: Value = serde_json::from_str(SYSTEM).unwrap();
    // Use a constant absent from the invariant so the symbolic obligations
    // can stay identical even though histories would require another event field.
    let mut spec: Value = serde_json::from_str(SPEC).unwrap();
    spec["inputs"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"tag","type":"u64"}));
    for n in ["base", "proposal"] {
        fs::write(d.join(n), spec.to_string()).unwrap();
    }
    system["events"] = json!(["requested", "tag"]);
    fs::write(d.join("new"), system.to_string()).unwrap();
    let changed = run(command(d).env("PATH", ""), 2);
    assert_eq!(changed["review"]["exit_code"], 0);
    assert_eq!(
        changed["review"]["before_sha256"],
        changed["review"]["after_sha256"]
    );
    assert_eq!(changed["system_changes"], json!(["events"]));
    assert_eq!(changed["approval_retained"], false);
    let result = replay(d, &changed, 0);
    assert_eq!(result["saved_exit_code"], 2);
    assert_eq!(result["review"]["queries_replayed"], 0);
    let out = command(d).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("events") && !text.contains("Approval retained"));
}

#[test]
fn changed_inputs_or_forged_retention_cannot_pass_replay() {
    let dir = setup();
    let d = dir.path();
    let mut spec: Value = serde_json::from_str(SPEC).unwrap();
    spec["requirements"][0]["approved"] = json!(false);
    fs::write(d.join("proposal"), spec.to_string()).unwrap();
    let report = run(&mut command(d), 2);
    assert_eq!(report["system_changes"], json!([]));
    assert_eq!(report["approval_retained"], false);
    for (path, value) in [
        ("/approval_retained", json!(true)),
        ("/exit_code", json!(0)),
        ("/system_changes", json!(["revision"])),
        ("/before/system_sha256", json!("other")),
        ("/review/claims/7/approval_retained", json!(false)),
    ] {
        let mut altered = report.clone();
        let field = altered.pointer_mut(path).unwrap();
        assert_ne!(*field, value);
        *field = value;
        replay(d, &altered, 2);
    }
    fs::write(d.join("old"), format!("{SYSTEM}\n")).unwrap();
    replay(d, &report, 2);
    replay(d, &json!([]), 2);
}

#[test]
fn require_both_systems_and_never_mix_local_and_committed_policies() {
    for args in [
        &["--baseline-system", "old"][..],
        &["--system", "new"][..],
        &[
            "--baseline-system",
            "old",
            "--system",
            "new",
            "--base",
            "HEAD",
        ][..],
        &[
            "--baseline-system",
            "old",
            "--system",
            "new",
            "--candidate",
            "HEAD",
        ][..],
        &["--baseline-system", "old", "--system", "new", "--repo", "."][..],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_parallax"))
            .args([
                "review-spec",
                "--baseline-spec",
                "unavailable-old",
                "--spec",
                "unavailable-new",
            ])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{out:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("Usage:"));
    }
}

#[test]
fn structural_review_preserves_every_field_and_rejects_proposal_self_approval() {
    let dir = setup();
    let d = dir.path();
    let mut old: Value = serde_json::from_str(SYSTEM).unwrap();
    old["approved"] = json!(false);
    fs::write(d.join("old"), old.to_string()).unwrap();
    let mut changed: Value = serde_json::from_str(SYSTEM).unwrap();
    changed["revision"] = json!(2);
    fs::write(d.join("new"), changed.to_string()).unwrap();
    let result = run(command(d).env("PATH", ""), 2);
    assert_eq!(result["system_changes"], json!(["revision", "approved"]));
    assert_eq!(result["approval_retained"], false);
    assert_eq!(result["review"]["claims"][8]["approval_retained"], false);
    let audit = replay(d, &result, 0);
    assert_eq!(audit["saved_exit_code"], 2);
    changed["events"] = json!(["processed"]);
    fs::write(d.join("new"), changed.to_string()).unwrap();
    let invalid = command(d).env("PATH", "").output().unwrap();
    assert_eq!(invalid.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("proposal"));
}
