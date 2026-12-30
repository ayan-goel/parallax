//! A reduced history must preserve the complete first failing transition.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn command(dir: &str, model: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples")
            .join(dir),
    )
    .env("PATH", "")
    .args([
        "trace",
        "--spec",
        "spec.json",
        "--system",
        "system.json",
        "--model",
        model,
        "--format",
        "json",
    ]);
    cmd
}

fn run(cmd: &mut Command, exit: i32) -> Value {
    let out = cmd.output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(exit),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(result["release_authority"], false);
    result
}

#[test]
fn preserve_completion_before_a_late_duplicate_and_reproduce_the_output() {
    let report = run(
        command("delivery", "duplicate.json").args(["--history", "history.json", "--reduce"]),
        0,
    );
    assert_eq!(report["target"], "trace_reduction");
    assert_eq!(report["status"], "reproduced");
    assert_eq!(report["failure_event"], 15);
    assert_eq!(report["original"]["events_requested"], 17);
    assert_eq!(report["kept_events"], json!([1, 4, 6, 12, 13, 14, 15]));
    let reduced = &report["reduced"];
    assert_eq!(reduced["events_requested"], 7);
    let last = &reduced["steps"][6];
    assert_eq!(last["violated"], json!(["DLV-05"]));
    assert_eq!(
        last["evaluation"],
        report["original"]["steps"][14]["evaluation"]
    );
    assert_eq!(last["evaluation"]["inputs"]["confirmed"], "60");
    assert_eq!(last["evaluation"]["outputs"]["credit"], "60");
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("repro.json");
    fs::write(&path, report["history"].to_string()).unwrap();
    let replay = run(
        command("delivery", "duplicate.json")
            .arg("--history")
            .arg(path),
        0,
    );
    assert_eq!(replay, *reduced);
}

#[test]
fn retain_exact_strings_and_the_original_event_numbers_at_the_limit() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("history.json");
    let events = vec![json!({"requested":"00030"}), json!({"requested":"30"})];
    let mut padded = vec![json!({"requested":"0000"}); 254];
    padded.extend(events.clone());
    fs::write(
        &path,
        json!({"constants":{"paid":"00100"},"events":padded}).to_string(),
    )
    .unwrap();
    let result = run(
        command("refunds", "double.json")
            .arg("--history")
            .arg(&path)
            .arg("--reduce"),
        0,
    );
    assert_eq!(result["kept_events"], json!([255, 256]));
    assert_eq!(
        result["history"],
        json!({"constants":{"paid":"00100"},"events":events})
    );
    assert_eq!(result["original"]["required_violations"], 1);
    let safe = run(
        command("refunds", "correct.json")
            .arg("--history")
            .arg(&path)
            .arg("--reduce"),
        0,
    );
    assert_eq!(safe["status"], "no_failure");
    assert!(safe["history"].is_null());
    assert!(safe["reduced"].is_null());
}

#[test]
fn ambiguous_delivery_histories_keep_the_crash_when_it_changes_state() {
    for (model, history, events) in [
        ("retry.json", "after.json", json!([1, 2, 3, 4])),
        ("skip.json", "before.json", json!([1, 2, 3])),
    ] {
        let report = run(
            command("provider-gap", model).args(["--history", history, "--reduce"]),
            0,
        );
        assert_eq!(report["kept_events"], events);
        assert_eq!(report["failure_event"], events.as_array().unwrap().len());
        assert_eq!(report["reduced"]["required_violations"], 1);
    }
}
