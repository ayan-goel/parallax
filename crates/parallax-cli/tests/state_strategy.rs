//! Repairs and case splits must include both generated obligations and
//! preserve the original system identity independently of JSON reformatting.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn command(mode: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/receipt-retirement"),
    );
    match mode {
        "repair" => cmd.args([
            "check-repair",
            "--model",
            "closed-only.json",
            "--replacement",
            "safe.json",
        ]),
        "failed" => cmd.args([
            "check-repair",
            "--model",
            "closed-only.json",
            "--replacement",
            "empty-only.json",
        ]),
        "split" => cmd.args([
            "check-split",
            "--model",
            "safe.json",
            "--plan",
            "split.json",
        ]),
        _ => unreachable!(),
    };
    cmd.args(["--spec", "spec.json"]);
    cmd
}

fn state(mode: &str) -> Command {
    let mut cmd = command(mode);
    cmd.args(["--system", "system.json"]);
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
    let report: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(report["exit_code"], code);
    assert_eq!(report["release_authority"], false);
    report
}

#[test]
fn recheck_both_induction_claims_on_every_edit_and_replay_their_violations() {
    for (mode, code) in [("repair", 0), ("failed", 1), ("split", 0)] {
        let report = run(&mut state(mode), code);
        assert_eq!(report["version"], 2);
        assert_eq!(
            report["state"]["expanded_spec_sha256"],
            report["original"]["spec_sha256"]
        );
        let original = &report["original"]["results"];
        assert_eq!(original.as_array().unwrap().len(), 11);
        assert_eq!(original[9]["id"], "IND-BASE");
        assert_eq!(original[10]["id"], "IND-STEP");
        if mode == "split" {
            assert_eq!(report["id"], "IND-STEP");
            assert_eq!(
                report["obligations"]["results"].as_array().unwrap().len(),
                3
            );
        } else {
            assert_eq!(report["binding"], "clear");
            assert_eq!(
                report["replacement"]["spec_sha256"],
                report["original"]["spec_sha256"]
            );
            assert_eq!(report["diagnoses"][0]["id"], "RET-05");
            assert_eq!(report["diagnoses"][1]["id"], "IND-STEP");
            assert_eq!(
                report["replacement"]["results"][10]["outcome"],
                if code == 0 { "proven" } else { "refuted" }
            );
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("saved");
        fs::write(&path, report.to_string()).unwrap();
        let result = run(state(mode).arg("--audit").arg(path), 0);
        assert_eq!(result["version"], 2);
        assert_eq!(result["saved_exit_code"], code);
        assert_eq!(result["state"], report["state"]);
        assert_eq!(result["original"]["queries_replayed"], 22);
        assert_eq!(
            result["follow_up"]["queries_replayed"],
            if mode == "split" { 6 } else { 22 }
        );
    }
}

#[test]
fn freeze_raw_inputs_and_reject_induction_downgrades_before_solver_access() {
    let report = run(&mut state("repair"), 0);
    let dir = tempfile::tempdir().unwrap();
    let saved = dir.path().join("saved");
    fs::write(&saved, report.to_string()).unwrap();
    let changed = dir.path().join("system");
    let system = include_str!("../../../examples/receipt-retirement/system.json");
    fs::write(&changed, format!("{system}\n")).unwrap();
    run(
        command("repair")
            .arg("--system")
            .arg(&changed)
            .arg("--audit")
            .arg(&saved)
            .env("PATH", ""),
        2,
    );
    run(
        command("repair").arg("--audit").arg(&saved).env("PATH", ""),
        2,
    );
    for key in [
        "original_spec_sha256",
        "system_sha256",
        "expanded_spec_sha256",
    ] {
        let mut altered = report.clone();
        altered["state"][key] = json!("forged");
        fs::write(&saved, altered.to_string()).unwrap();
        run(
            state("repair").arg("--audit").arg(&saved).env("PATH", ""),
            2,
        );
    }
    let mut pending: Value = serde_json::from_str(system).unwrap();
    pending["approved"] = json!(false);
    fs::write(&changed, pending.to_string()).unwrap();
    let rejected = run(command("repair").arg("--system").arg(&changed), 2);
    assert_eq!(rejected["original"]["results"][10]["approved"], false);
    assert_eq!(rejected["replacement"]["decision"], "incomplete");
}

#[test]
fn split_preserves_the_same_manifest_as_induction_and_cannot_hide_an_edited_step() {
    let mut induct = Command::new(env!("CARGO_BIN_EXE_parallax"));
    induct
        .current_dir(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/receipt-retirement"),
        )
        .args([
            "induct",
            "--spec",
            "spec.json",
            "--model",
            "safe.json",
            "--system",
            "system.json",
            "--format",
            "json",
        ]);
    let out = induct.output().unwrap();
    assert!(out.status.success());
    let direct: Value = serde_json::from_slice(&out.stdout).unwrap();
    let mut split = run(&mut state("split"), 0);
    assert_eq!(
        split["state"]["original_spec_sha256"],
        direct["original_spec_sha256"]
    );
    assert_eq!(split["state"]["system_sha256"], direct["system_sha256"]);
    assert_eq!(
        split["original"]["spec_sha256"],
        direct["report"]["spec_sha256"]
    );
    assert_eq!(
        split["original"]["smt_prefix"],
        direct["report"]["smt_prefix"]
    );
    for (actual, expected) in split["original"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .zip(direct["report"]["results"].as_array().unwrap())
    {
        for key in [
            "id", "revision", "approved", "required", "assert", "when", "outcome",
        ] {
            assert_eq!(actual[key], expected[key]);
        }
    }
    split["original"]["results"][10]["assert"] = json!({"bool":true});
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("edited");
    fs::write(&file, split.to_string()).unwrap();
    let rejected = run(state("split").arg("--audit").arg(&file).env("PATH", ""), 2);
    assert_eq!(rejected["original"]["queries_replayed"], 0);
}
