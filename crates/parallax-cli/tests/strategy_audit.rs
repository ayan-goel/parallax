//! Supply original inputs independently and keep strategy failures separate from audit failures.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn command(mode: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"));
    let (name, model, flags) = match mode {
        "split" => (
            "check-split",
            "fees/correct.json",
            vec!["--plan", "agents/split.json"],
        ),
        "repair" => (
            "check-repair",
            "fees/threshold.json",
            vec!["--replacement", "fees/correct.json"],
        ),
        "plan_advice" => (
            "advise",
            "fees/correct.json",
            vec!["--id", "FEE-04", "--recorded", "agents/plan-advice.json"],
        ),
        "repair_advice" => (
            "advise",
            "fees/threshold.json",
            vec!["--id", "FEE-01", "--recorded", "agents/repair-advice.json"],
        ),
        _ => unreachable!(),
    };
    cmd.arg(name)
        .args(["--spec", "fees/spec.json", "--model", model])
        .args(flags);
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
        .unwrap_or_else(|_| panic!("{cmd:?}: {}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(result["exit_code"], code);
    assert_eq!(result["release_authority"], false);
    result
}

fn audit(mode: &str, saved: &Value, code: i32) -> Value {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("proof");
    fs::write(&path, saved.to_string()).unwrap();
    run(command(mode).arg("--audit").arg(path), code)
}

#[test]
fn complete_splits_and_repairs_replay_every_obligation() {
    for mode in ["split", "repair", "plan_advice", "repair_advice"] {
        let saved = run(&mut command(mode), 0);
        let result = audit(mode, &saved, 0);
        let checked = if mode.ends_with("advice") {
            assert_eq!(result["target"], "model_advice_replay");
            &result["check"]
        } else {
            &result
        };
        assert_eq!(checked["target"], "strategy_replay");
        assert_eq!(checked["saved_exit_code"], 0);
        assert_eq!(checked["original"]["queries_replayed"], 10);
        assert_eq!(
            checked["follow_up"]["queries_replayed"],
            if mode.contains("repair") { 10 } else { 6 }
        );
    }
}

#[test]
fn reject_modified_originals_generated_claims_and_diagnoses() {
    for (mode, paths) in [
        (
            "split",
            vec![
                "/obligations/results/1/assert",
                "/plan_sha256",
                "/id",
                "/obligations/results/0/queries/1/suffix",
            ],
        ),
        (
            "repair",
            vec![
                "/diagnoses/0/repaired",
                "/diagnoses/0/dependencies",
                "/binding",
                "/location",
                "/replacement/results/0/approved",
            ],
        ),
    ] {
        let saved = run(&mut command(mode), 0);
        for key in paths.into_iter().chain([
            "/exit_code",
            "/diagnostic",
            "/release_authority",
            "/original/decision",
        ]) {
            let mut forged = saved.clone();
            *forged.pointer_mut(key).unwrap() = json!("changed");
            let result = audit(mode, &forged, 2);
            assert!(result["diagnostic"].is_string(), "{mode} {key}");
        }
        let mut missing = saved;
        missing.as_object_mut().unwrap().remove("diagnostic");
        audit(mode, &missing, 2);
    }
}

#[test]
fn advisory_envelope_cannot_substitute_its_own_plan_or_replace_the_checked_attempt() {
    for mode in ["plan_advice", "repair_advice"] {
        let original = run(&mut command(mode), 0);
        for key in [
            "/id",
            "/original/decision",
            "/advice/explanation",
            "/check/original/exit_code",
            "/check/exit_code",
            "/provider",
        ] {
            let mut forged = original.clone();
            *forged.pointer_mut(key).unwrap() = json!("changed");
            audit(mode, &forged, 2);
        }
        let mut forged = original.clone();
        forged["check"]["unrequested"] = json!(true);
        audit(mode, &forged, 2);
    }
}

#[test]
fn incomplete_or_failed_strategy_does_not_become_an_approved_result() {
    let tmp = tempfile::tempdir().unwrap();
    for (mode, key, change, exit) in [
        (
            "repair",
            "/replacement/bindings/0/value",
            json!({"bool":false}),
            1,
        ),
        (
            "plan",
            "/plan/cases",
            json!([{"lt":[{"ref":"amount"},{"u64":40}]},{"lt":[{"u64":40},{"ref":"amount"}]}]),
            2,
        ),
    ] {
        let d = tmp.path();
        let mut reply: Value = serde_json::from_str(if mode == "plan" {
            include_str!("../../../examples/agents/plan-advice.json")
        } else {
            include_str!("../../../examples/agents/repair-advice.json")
        })
        .unwrap();
        *reply.pointer_mut(key).unwrap() = change;
        fs::write(d.join("reply"), reply.to_string()).unwrap();
        let (model, id) = if mode == "plan" {
            ("fees/correct.json", "FEE-04")
        } else {
            ("fees/threshold.json", "FEE-01")
        };
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
        cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"))
            .args([
                "advise",
                "--spec",
                "fees/spec.json",
                "--model",
                model,
                "--id",
                id,
                "--recorded",
            ])
            .arg(d.join("reply"));
        let saved = run(&mut cmd, exit);
        fs::write(d.join("proof"), saved.to_string()).unwrap();
        let checked = run(cmd.arg("--audit").arg(d.join("proof")), 0);
        assert_eq!(checked["saved_exit_code"], exit);
        assert_eq!(checked["check"]["saved_exit_code"], exit);
    }
}

#[test]
fn audit_rejects_direct_and_session_providers_before_io() {
    for flags in [&["--codex"][..], &["--session", "."]] {
        let out = Command::new(env!("CARGO_BIN_EXE_parallax"))
            .env("PATH", "")
            .args([
                "advise", "--spec", "missing", "--model", "missing", "--id", "X", "--audit", "bad",
            ])
            .args(flags)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn replay_requires_the_original_budget_and_a_conclusive_run() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("proof");
    let saved = run(&mut command("split"), 0);
    fs::write(&path, saved.to_string()).unwrap();
    let mismatch = run(
        command("split")
            .arg("--audit")
            .arg(&path)
            .args(["--timeout-ms", "123"]),
        2,
    );
    assert_eq!(mismatch["original"]["queries_replayed"], 0);
    let tool = run(
        command("split").arg("--audit").arg(&path).env("PATH", ""),
        3,
    );
    assert_eq!(tool["original"]["exit_code"], 3);
    assert!(tool["follow_up"].is_null());
    let unresolved = run(command("split").args(["--timeout-ms", "0"]), 2);
    audit("split", &unresolved, 2);
    fs::write(&path, saved.to_string().replacen('{', "{\"version\":1,", 1)).unwrap();
    let invalid = run(
        command("split").arg("--audit").arg(&path).env("PATH", ""),
        2,
    );
    assert!(invalid["original"].is_null());
}

#[test]
fn reject_non_objects_and_missing_evidence() {
    for mode in ["split", "repair", "plan_advice", "repair_advice"] {
        for bad in [
            json!(null),
            json!([]),
            json!({"original":null,"check":false}),
        ] {
            audit(mode, &bad, 2);
        }
    }
}

#[test]
fn copied_advice_cannot_promote_an_unapproved_target_or_swap_a_valid_reply() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let original = run(&mut command("repair_advice"), 0);
    let mut forged = original.clone();
    forged["original"]["results"][0]["approved"] = json!(false);
    forged["check"]["original"] = forged["original"].clone();
    let rejected = audit("repair_advice", &forged, 2);
    assert!(rejected["check"].is_null());
    fs::write(d.join("saved"), original.to_string()).unwrap();
    let mut different = original["advice"].clone();
    different["hints"] = json!(["A different suggestion"]);
    fs::write(d.join("reply"), different.to_string()).unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"))
        .env("PATH", "")
        .args([
            "advise",
            "--spec",
            "fees/spec.json",
            "--model",
            "fees/threshold.json",
            "--id",
            "FEE-01",
            "--recorded",
        ])
        .arg(d.join("reply"))
        .arg("--audit")
        .arg(d.join("saved"));
    assert!(run(&mut cmd, 2)["check"].is_null());
}
