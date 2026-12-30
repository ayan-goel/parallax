//! Compare an identical event log under two independent model resets.
use serde_json::{json, Value};
use std::{path::Path, process::Command};

fn command(model: &str, history: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/receipt-retirement"),
    )
    .env("PATH", "")
    .args([
        "trace",
        "--spec",
        "spec.json",
        "--system",
        "system.json",
        "--history",
        history,
        "--model",
        model,
    ]);
    cmd
}

fn run(cmd: &mut Command) -> Value {
    let out = cmd.args(["--format", "json"]).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn losing_a_receipt_and_paying_twice_happen_on_different_events() {
    for (source, history, lost, paid) in [
        ("closed-only.json", "backlog.json", 5, 6),
        ("empty-only.json", "open.json", 3, 5),
    ] {
        let before = run(&mut command(source, history));
        let after = run(&mut command("safe.json", history));
        let report = run(command(source, history).args(["--replacement", "safe.json"]));
        assert_eq!(report["target"], "trace_comparison");
        assert_eq!(report["version"], 1);
        assert_eq!(report["release_authority"], false);
        assert_eq!(report["original"], before);
        assert_eq!(report["replacement"], after);
        assert_eq!(report["status"], "original_only_failed");
        assert_eq!(report["original_failure"], lost);
        assert_eq!(report["first_difference"], lost);
        assert!(report["replacement_failure"].is_null());
        assert_eq!(
            report["first_output_changes"]["next_receipt"],
            json!({"event":lost,"before":"false","after":"true"})
        );
        assert_eq!(
            report["first_output_changes"]["credit"],
            json!({"event":paid,"before":"40","after":"0"})
        );
        let reversed = run(command("safe.json", history).args(["--replacement", source]));
        assert_eq!(reversed["status"], "replacement_only_failed");
        assert_eq!(reversed["replacement_failure"], lost);
    }
}

#[test]
fn passing_one_history_cannot_hide_a_new_failure_in_another() {
    for (history, status) in [
        ("backlog.json", "original_only_failed"),
        ("open.json", "replacement_only_failed"),
    ] {
        let report =
            run(command("closed-only.json", history).args(["--replacement", "empty-only.json"]));
        assert_eq!(report["status"], status);
    }
    let same = run(command("safe.json", "backlog.json").args(["--replacement", "safe.json"]));
    assert_eq!(same["status"], "neither_failed");
    assert_eq!(same["first_output_changes"], json!({}));
    assert!(same["first_difference"].is_null());
    let failed = run(
        command("closed-only.json", "backlog.json").args(["--replacement", "closed-only.json"])
    );
    assert_eq!(failed["status"], "both_failed");
    assert!(failed["first_difference"].is_null());
}

#[test]
fn compare_the_entire_history_and_never_accept_a_reduction_flag() {
    let out = command("closed-only.json", "backlog.json")
        .args(["--replacement", "safe.json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.contains("Event 6")
            && text.contains("credit")
            && text.contains("no release authority")
    );
    let bad = command("missing", "missing")
        .args(["--replacement", "missing", "--reduce"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
    assert_eq!(
        command("safe.json", "open.json")
            .args(["--replacement", "absent"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(3)
    );
}
