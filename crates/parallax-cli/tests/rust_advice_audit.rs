//! A saved diagnostic must account for the edit and the original compiled failures.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

const BAD: &str = include_str!("../../../examples/fees/threshold.rs");
const BASE: &str = include_str!("../../../examples/fees/before.rs");
const SPEC: &str = include_str!("../../../examples/fees/spec.json");
const ADVICE: &str = include_str!("../../../examples/agents/rust-advice.json");

fn command(d: &Path, id: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(d).args([
        "advise-rust",
        "--spec",
        "spec",
        "--base",
        "base",
        "--candidate",
        "candidate",
        "--id",
        id,
    ]);
    cmd
}

fn run(cmd: &mut Command, code: i32) -> Value {
    let out = cmd.output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(code),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{cmd:?}: {}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(result["exit_code"], code);
    assert_eq!(result["release_authority"], false);
    result
}

fn prepare(d: &Path, candidate: &str, op: &str, pending: bool, exit: i32) -> Value {
    let mut spec: Value = serde_json::from_str(SPEC).unwrap();
    if pending {
        spec["requirements"][1]["approved"] = json!(false);
    }
    let mut suggestion: Value = serde_json::from_str(ADVICE).unwrap();
    suggestion["operator"] = json!(op);
    fs::write(d.join("spec"), spec.to_string()).unwrap();
    fs::write(d.join("base"), BASE).unwrap();
    fs::write(d.join("candidate"), candidate).unwrap();
    fs::write(d.join("reply"), suggestion.to_string()).unwrap();
    let doc = run(command(d, "FEE-01").args(["--recorded", "reply"]), exit);
    fs::write(d.join("saved"), doc.to_string()).unwrap();
    doc
}

fn audit(d: &Path) -> Command {
    let mut cmd = command(d, "FEE-01");
    cmd.args(["--recorded", "reply", "--audit", "saved"]);
    cmd
}

#[test]
fn reproduces_multiple_compiled_failures_and_keeps_the_saved_outcome() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let two = BAD.replace(">=", "<");
    for (candidate, op, pending, exit, count) in [
        (&two[..], ">", false, 0, 2),
        (BAD, "<", false, 1, 1),
        (BAD, ">", true, 2, 1),
    ] {
        let saved = prepare(d, candidate, op, pending, exit);
        let report = run(&mut audit(d), 0);
        assert_eq!(report["target"], "rust_advice_replay");
        assert_eq!(report["version"], 1);
        assert_eq!(report["saved_exit_code"], exit);
        assert_eq!(report["original"]["saved_decision"], "fail");
        assert_eq!(
            report["replacement"]["saved_decision"],
            saved["replacement"]["decision"]
        );
        assert_eq!(report["witnesses_replayed"], count);
        assert_eq!(report["original"]["model_audit"]["queries_replayed"], 10);
        assert_eq!(report["replacement"]["model_audit"]["queries_replayed"], 10);
        assert_eq!(fs::read_to_string(d.join("candidate")).unwrap(), candidate);
    }
}

#[test]
fn reject_forged_edit_reports_and_mismatched_inputs() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let saved = prepare(d, BAD, ">", false, 0);
    for (path, value) in [
        ("/release_authority", json!(true)),
        ("/exit_code", json!(1)),
        ("/id", json!("FEE-02")),
        ("/edit/byte_start", json!(0)),
        ("/advice/operator", json!("<")),
        ("/diagnostic", json!("fake")),
        ("/original/replays/0/observed/0", json!(999)),
        (
            "/replacement/report/results/0/queries/1/suffix",
            json!("invalid"),
        ),
        ("/witnesses/0/resolved", json!(false)),
        ("/witnesses/0/replacement/1", json!(999)),
        ("/witnesses", json!([])),
    ] {
        let mut altered = saved.clone();
        let field = altered.pointer_mut(path).unwrap();
        assert_ne!(field, &value);
        *field = value;
        fs::write(d.join("saved"), altered.to_string()).unwrap();
        let check = run(&mut audit(d), 2);
        assert!(check["diagnostic"].is_string(), "{path}");
    }
    fs::write(
        d.join("saved"),
        saved.to_string().replacen('{', "{\"version\":1,", 1),
    )
    .unwrap();
    run(&mut audit(d), 2);
    fs::write(d.join("saved"), saved.to_string()).unwrap();
    run(audit(d).args(["--timeout-ms", "11"]), 2);
    run(audit(d).env("PATH", ""), 3);
    run(
        command(d, "FEE-02").args(["--audit", "saved", "--recorded", "reply"]),
        2,
    );
    fs::write(d.join("reply"), ADVICE.replace("strict", "different")).unwrap();
    run(audit(d).env("PATH", ""), 2);
}

#[test]
fn audit_never_selects_a_live_provider_or_session() {
    let tmp = tempfile::tempdir().unwrap();
    for flags in [&["--codex"][..], &["--session", "."], &[]] {
        let result = command(tmp.path(), "FEE-01")
            .args(["--audit", "missing"])
            .args(flags)
            .env("PATH", "")
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8_lossy(&result.stderr).contains("--audit") || flags.is_empty());
    }
}

#[test]
fn malformed_documents_stop_before_any_execution() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    for (name, contents) in [
        ("spec", SPEC),
        ("candidate", BAD),
        ("base", BASE),
        ("reply", ADVICE),
    ] {
        fs::write(d.join(name), contents).unwrap();
    }
    for document in [
        "[]",
        "42",
        "false",
        "null",
        "{}",
        "{\"target\":\"rust_advice\"}",
    ] {
        fs::write(d.join("saved"), document).unwrap();
        let check = run(audit(d).env("PATH", ""), 2);
        assert!(check["original"].is_null());
    }
}
