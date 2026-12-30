//! Induction changes are separate from business claims. Compare every
//! prediction to fresh verification with exactly the same system.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn cmd() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_parallax"));
    c.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/receipt-retirement"));
    c
}

fn impact(after: impl AsRef<Path>) -> Command {
    let mut c = cmd();
    c.args([
        "impact",
        "--spec",
        "spec.json",
        "--before",
        "safe.json",
        "--after",
    ])
    .arg(after.as_ref());
    c
}

fn run(cmd: &mut Command, code: i32) -> Value {
    let result = cmd.args(["--format", "json"]).output().unwrap();
    assert_eq!(
        result.status.code(),
        Some(code),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_slice(&result.stdout).unwrap()
}

fn assert_direct(report: &Value, side: &str, model: &str, code: i32) {
    let fresh = run(
        cmd().args([
            "induct",
            "--model",
            model,
            "--spec",
            "spec.json",
            "--system",
            "system.json",
        ]),
        code,
    );
    assert_eq!(report["system_sha256"], fresh["system_sha256"]);
    assert_eq!(
        report[format!("{side}_spec_sha256")],
        fresh["original_spec_sha256"]
    );
    let nested = &report["impact"][side];
    for key in [
        "spec_sha256",
        "model_sha256",
        "smt_prefix",
        "decision",
        "exit_code",
    ] {
        assert_eq!(nested[key], fresh["report"][key], "{key}");
    }
    let rows = nested["results"].as_array().unwrap();
    assert_eq!(rows.len(), 11);
    for (row, other) in rows
        .iter()
        .zip(fresh["report"]["results"].as_array().unwrap())
    {
        for key in [
            "id", "revision", "when", "assert", "outcome", "approved", "required",
        ] {
            assert_eq!(row[key], other[key], "{side} {key}");
        }
    }
}

#[test]
fn premature_cleanup_expires_only_the_receipt_and_inductive_step() {
    let report = run(
        impact("closed-only.json").args(["--system", "system.json"]),
        0,
    );
    assert_eq!(report["version"], 1);
    assert_eq!(report["target"], "state_impact");
    assert_eq!(report["exit_code"], 0);
    assert_eq!(report["release_authority"], false);
    assert_direct(&report, "before", "safe.json", 0);
    assert_direct(&report, "after", "closed-only.json", 1);
    let data = &report["impact"];
    assert_eq!(data["before_solver_calls"], 22);
    assert_eq!(data["after_solver_calls"], 22);
    let rows = data["claims"].as_array().unwrap();
    assert_eq!(rows.len(), 11);
    for r in rows {
        if r["id"] == "RET-05" || r["id"] == "IND-STEP" {
            assert_eq!(r["action"], "rerun");
            assert_eq!(r["outcome"], "refuted");
            assert!(r["path"]
                .as_array()
                .unwrap()
                .contains(&json!("model.clear")));
        } else {
            assert_eq!(r["action"], "reuse_candidate");
            assert_eq!(r["prediction_validated"], true);
        }
    }
    let text = impact("closed-only.json")
        .args(["--system", "system.json"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8(text.stdout).unwrap();
    assert!(
        stdout.contains("IND-STEP")
            && stdout.contains("model.clear")
            && stdout.contains("Pass → Fail")
    );
}

#[test]
fn reset_edits_and_changed_business_approval_are_independent() {
    let dir = tempfile::tempdir().unwrap();
    let model = dir.path().join("reset");
    let mut changed: Value = serde_json::from_str(include_str!(
        "../../../examples/receipt-retirement/safe.json"
    ))
    .unwrap();
    changed["bindings"][1]["value"] = json!({"bool":true});
    fs::write(&model, changed.to_string()).unwrap();
    let spec = dir.path().join("changed_spec");
    let mut revised: Value = serde_json::from_str(include_str!(
        "../../../examples/receipt-retirement/spec.json"
    ))
    .unwrap();
    revised["requirements"][2]["approved"] = json!(false);
    fs::write(&spec, revised.to_string()).unwrap();
    let report = run(
        impact(&model)
            .args(["--system", "system.json", "--after-spec"])
            .arg(spec),
        0,
    );
    assert_ne!(report["before_spec_sha256"], report["after_spec_sha256"]);
    let rows = &report["impact"]["claims"];
    assert_eq!(rows[2]["action"], "rerun");
    assert_eq!(rows[2]["reason"], "approval missing or changed");
    assert_eq!(rows[9]["id"], "IND-BASE");
    assert_eq!(rows[9]["outcome"], "refuted");
    assert_eq!(rows[10]["prediction_validated"], true);
}

#[test]
fn missing_solver_unapproved_invariant_and_zero_budget_never_pass() {
    let dir = tempfile::tempdir().unwrap();
    let system = dir.path().join("draft");
    let mut draft: Value = serde_json::from_str(include_str!(
        "../../../examples/receipt-retirement/system.json"
    ))
    .unwrap();
    draft["approved"] = json!(false);
    fs::write(&system, draft.to_string()).unwrap();
    let waiting = run(impact("safe.json").arg("--system").arg(&system), 2);
    for i in [9, 10] {
        assert_eq!(waiting["impact"]["claims"][i]["action"], "rerun");
        assert_eq!(
            waiting["impact"]["claims"][i]["reason"],
            "approval missing or changed"
        );
    }
    let no_tool = run(
        impact("safe.json")
            .args(["--system", "system.json"])
            .env("PATH", ""),
        3,
    );
    assert_eq!(no_tool["exit_code"], 3);
    let zero = run(
        impact("safe.json").args(["--system", "system.json", "--timeout-ms", "0"]),
        2,
    );
    assert_eq!(zero["impact"]["after_solver_calls"], 0);
    assert!(zero["impact"]["claims"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["prediction_validated"].is_null()));
}
