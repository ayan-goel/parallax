//! Exercise the direct model advisor with real Z3 and a local CLI double.
#![cfg(unix)]

use serde_json::{json, Value};
use std::{
    env, fs,
    os::unix::fs::{symlink, PermissionsExt},
    process::Command,
};

const SPEC: &str = include_str!("../../../examples/fees/spec.json");
const MODEL: &str = include_str!("../../../examples/fees/threshold.json");
const REPAIR: &str = include_str!("../../../examples/agents/repair-advice.json");

fn advise(spec: &str, model: &str, id: &str, response: Option<&str>, exit: i32) -> Value {
    advise_with_system(spec, model, id, response, exit, None)
}

fn advise_with_system(
    spec: &str,
    model: &str,
    id: &str,
    response: Option<&str>,
    exit: i32,
    system: Option<&str>,
) -> Value {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::write(dir.join("spec.json"), spec).unwrap();
    fs::write(dir.join("model.json"), model).unwrap();

    // Restrict PATH to these two executables so a broken fake cannot fall
    // through to an installed Codex client.
    let z3 = env::split_paths(&env::var_os("PATH").unwrap())
        .map(|d| d.join("z3"))
        .find(|p| p.is_file())
        .expect("Z3 on PATH");
    symlink(z3.canonicalize().unwrap(), dir.join("z3")).unwrap();
    let binary = dir.join("codex");
    fs::write(
        &binary,
        r#"#!/bin/sh
set -eu
if [ "$1" = login ]; then
    echo login >> "$0.calls"
    echo 'Logged in using ChatGPT'
    exit 0
fi
echo exec >> "$0.calls"
printf '%s\n' "$@" > "$0.args"
/bin/cat > "$0.input"
/bin/cat "$0.reply"
"#,
    )
    .unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o700)).unwrap();
    if let Some(document) = response {
        let envelope = json!({"document": document}).to_string();
        let item = json!({"type":"item.completed","item":{"type":"agent_message","text":envelope}});
        let end = json!({"type":"turn.completed"});
        fs::write(dir.join("codex.reply"), format!("{item}\n{end}\n")).unwrap();
    }
    let mut command = Command::new(env!("CARGO_BIN_EXE_parallax"));
    if let Some(system) = system {
        fs::write(dir.join("system.json"), system).unwrap();
    }
    let output = command
        .current_dir(dir)
        .env("PATH", dir)
        .args([
            "advise",
            "--spec",
            "spec.json",
            "--model",
            "model.json",
            "--id",
            id,
            "--codex",
        ])
        .args(system.into_iter().flat_map(|_| ["--system", "system.json"]))
        .output()
        .unwrap();
    let calls = dir.join("codex.calls");
    if response.is_some() {
        assert_eq!(fs::read_to_string(calls).unwrap(), "login\nexec\n");
        let args = fs::read_to_string(dir.join("codex.args")).unwrap();
        assert!(args.contains("forced_login_method=\"chatgpt\""));
        assert!(fs::read_to_string(dir.join("codex.input"))
            .unwrap()
            .contains(id));
    } else {
        assert!(!calls.exists(), "invalid request reached Codex");
    }
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["provider"], "codex");
    assert_eq!(report["release_authority"], false);
    if system.is_some() {
        assert_eq!(report["original"]["results"].as_array().unwrap().len(), 11);
        assert_eq!(report["original"]["results"][10]["outcome"], "refuted");
        assert_eq!(report["version"], 2);
    } else {
        assert_eq!(report["original"]["results"].as_array().unwrap().len(), 5);
        assert_eq!(report["original"]["results"][0]["outcome"], "refuted");
    }
    assert_eq!(output.status.code(), Some(exit), "{}", report["diagnostic"]);
    assert_eq!(report["exit_code"], exit);
    if exit >= 2 {
        assert!(report["diagnostic"].is_string());
        assert!(report["advice"].is_null() && report["check"].is_null());
    }
    report
}

#[test]
fn unknown_target_stops_before_login() {
    advise(SPEC, MODEL, "MISSING", None, 2);
}

#[test]
fn unapproved_target_stops_before_login() {
    let mut spec: Value = serde_json::from_str(SPEC).unwrap();
    spec["requirements"][0]["approved"] = json!(false);
    advise(&spec.to_string(), MODEL, "FEE-01", None, 2);
}

#[test]
fn oversized_prompt_data_stops_before_login() {
    let padded = format!("{MODEL}{}", " ".repeat(16 * 1024));
    advise(SPEC, &padded, "FEE-01", None, 2);
}

#[test]
fn direct_repair_rechecks_the_frozen_model_and_replays_the_failure() {
    let report = advise(SPEC, MODEL, "FEE-01", Some(REPAIR), 0);
    assert_eq!(report["original"]["decision"], "fail");
    assert_eq!(report["check"]["original"], report["original"]);
    assert_eq!(report["check"]["replacement"]["decision"], "pass");
    assert_eq!(report["check"]["diagnoses"][0]["repaired"], true);
}

#[test]
fn a_valid_split_cannot_hide_a_different_violation() {
    let plan = include_str!("../../../examples/agents/plan-advice.json");
    let report = advise(SPEC, MODEL, "FEE-04", Some(plan), 1);
    assert_eq!(report["check"]["original"], report["original"]);
    let rows = report["check"]["obligations"]["results"]
        .as_array()
        .unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["id"], "SPLIT-COVERAGE");
    assert!(rows
        .iter()
        .all(|row| row["outcome"] == "proven" && row["approved"] == false));
}

#[test]
fn malformed_provider_reply_is_a_redacted_execution_failure() {
    let report = advise(SPEC, MODEL, "FEE-01", Some("private invalid reply"), 3);
    assert_eq!(report["original"]["decision"], "fail");
    assert!(!report.to_string().contains("private invalid reply"));
}

#[test]
fn direct_induction_request_uses_the_expanded_manifest_and_checks_both_claims() {
    let spec = include_str!("../../../examples/receipt-retirement/spec.json");
    let system = include_str!("../../../examples/receipt-retirement/system.json");
    let model = include_str!("../../../examples/receipt-retirement/closed-only.json");
    let replacement: Value = serde_json::from_str(include_str!(
        "../../../examples/receipt-retirement/safe.json"
    ))
    .unwrap();
    let reply=json!({"explanation":"Require an empty queue.","hints":[],"plan":null,"replacement":replacement}).to_string();
    let report = advise_with_system(spec, model, "IND-STEP", Some(&reply), 0, Some(system));
    assert_eq!(report["check"]["diagnoses"][1]["id"], "IND-STEP");
    assert_eq!(report["check"]["replacement"]["decision"], "pass");
    assert_eq!(
        report["state"]["expanded_spec_sha256"],
        report["check"]["replacement"]["spec_sha256"]
    );
    let mut draft: Value = serde_json::from_str(system).unwrap();
    draft["approved"] = json!(false);
    advise_with_system(spec, model, "IND-STEP", None, 2, Some(&draft.to_string()));
}
