//! State advisor requests bind the raw inputs even when the normalized
//! induction obligations and the selected solver witness do not change.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

const SPEC: &str = include_str!("../../../examples/receipt-retirement/spec.json");
const SYSTEM: &str = include_str!("../../../examples/receipt-retirement/system.json");
const SAFE: &str = include_str!("../../../examples/receipt-retirement/safe.json");
const WRONG: &str = include_str!("../../../examples/receipt-retirement/closed-only.json");

fn setup() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, bytes) in [
        ("spec", SPEC),
        ("system", SYSTEM),
        ("wrong", WRONG),
        ("safe", SAFE),
    ] {
        fs::write(dir.path().join(name), bytes).unwrap();
    }
    dir
}

fn advise(dir: &Path, model: &str, id: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(dir).args([
        "advise", "--system", "system", "--spec", "spec", "--model", model, "--id", id,
    ]);
    cmd
}

fn run(cmd: &mut Command, code: i32) -> Value {
    let output = cmd.output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(code),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(result["exit_code"], code);
    assert_eq!(result["release_authority"], false);
    result
}

#[test]
fn state_only_changes_invalidate_the_advisor_reply_and_the_saved_report() {
    let dir = setup();
    let d = dir.path();
    let mut cmd = advise(d, "wrong", "IND-STEP");
    cmd.args(["--session", "."]);
    let task = run(&mut cmd, 2);
    assert_eq!(task["status"], "awaiting_response");
    assert!(task["prompt"].as_str().unwrap().contains("IND-BASE"));
    assert!(task["prompt"].as_str().unwrap().contains("RET-05"));
    let reply = d.join(task["response_file"].as_str().unwrap());
    let replacement: Value = serde_json::from_str(SAFE).unwrap();
    fs::write(
        &reply,
        json!({"explanation":"Keep the receipt until all queued requests drain.",
        "hints":[],"plan":null,"replacement":replacement})
        .to_string(),
    )
    .unwrap();
    let result = run(&mut cmd, 0);
    assert_eq!(result["version"], 2);
    assert_eq!(result["original"], result["check"]["original"]);
    assert_eq!(result["check"]["diagnoses"][1]["id"], "IND-STEP");
    assert_eq!(result["check"]["diagnoses"][1]["repaired"], true);
    assert_eq!(
        result["check"]["replacement"]["results"]
            .as_array()
            .unwrap()
            .len(),
        11
    );
    fs::write(d.join("saved"), result.to_string()).unwrap();
    let mut replay = advise(d, "wrong", "IND-STEP");
    replay
        .arg("--recorded")
        .arg(&reply)
        .args(["--audit", "saved"]);
    let verified = run(&mut replay, 0);
    assert_eq!(verified["state"], result["state"]);
    assert_eq!(verified["version"], 2);
    assert_eq!(verified["check"]["follow_up"]["queries_replayed"], 22);
    for (file, bytes) in [("system", SYSTEM), ("spec", SPEC)] {
        fs::write(d.join(file), format!("{bytes}\n")).unwrap();
        let other = run(&mut cmd, 2);
        assert_ne!(task["response_file"], other["response_file"]);
        assert_eq!(task["prompt"], other["prompt"]);
        let invalid = run(replay.env("PATH", ""), 2);
        assert!(invalid["check"].is_null());
        fs::write(d.join(file), bytes).unwrap();
    }
    assert_eq!(fs::read_to_string(d.join("wrong")).unwrap(), WRONG);
}

#[test]
fn case_advice_cannot_skip_the_unrelated_business_requirements() {
    let dir = setup();
    let d = dir.path();
    let plan: Value = serde_json::from_str(include_str!(
        "../../../examples/receipt-retirement/split.json"
    ))
    .unwrap();
    fs::write(
        d.join("plan"),
        json!({"explanation":"Check open and closed senders separately.",
        "hints":[],"plan":plan,"replacement":null})
        .to_string(),
    )
    .unwrap();
    let report = run(
        advise(d, "safe", "IND-STEP").args(["--recorded", "plan"]),
        0,
    );
    assert_eq!(report["version"], 2);
    assert_eq!(report["original"]["results"].as_array().unwrap().len(), 11);
    assert_eq!(
        report["check"]["obligations"]["results"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let mut system: Value = serde_json::from_str(SYSTEM).unwrap();
    system["approved"] = json!(false);
    fs::write(d.join("system"), system.to_string()).unwrap();
    let blocked = run(advise(d, "safe", "IND-STEP").args(["--session", "."]), 2);
    assert_eq!(blocked["target"], "advice");
    assert_eq!(blocked["original"]["decision"], "incomplete");
    assert!(blocked["check"].is_null());
    assert!(blocked["response_file"].is_null());
}

#[test]
fn provider_read_errors_preserve_the_original_stateful_failure() {
    let dir = setup();
    let result = run(
        advise(dir.path(), "wrong", "RET-05").args(["--recorded", "absent"]),
        3,
    );
    assert_eq!(result["version"], 2);
    assert!(result["state"]["system_sha256"].is_string());
    assert_eq!(result["original"]["results"][10]["outcome"], "refuted");
    assert!(result["check"].is_null());
}
