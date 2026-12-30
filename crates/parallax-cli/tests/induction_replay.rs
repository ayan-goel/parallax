//! Bind the original state inputs to the generated manifest and fresh proof.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/refunds")
}

fn cli(command: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(fixtures()).arg(command);
    cmd
}

fn inputs(cmd: &mut Command, spec: &Path, model: &Path, system: &Path) {
    cmd.arg("--spec")
        .arg(spec)
        .arg("--model")
        .arg(model)
        .arg("--system")
        .arg(system);
}

fn result(cmd: &mut Command, code: i32) -> Value {
    let output = cmd.args(["--format", "json"]).output().unwrap();
    let data: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{cmd:?} · {}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(output.status.code(), Some(code), "{cmd:?} · {data}");
    assert_eq!(data["exit_code"], code);
    data
}

fn save(path: &Path, model: &Path, code: i32) -> Value {
    let mut cmd = cli("induct");
    inputs(
        &mut cmd,
        Path::new("spec.json"),
        model,
        Path::new("system.json"),
    );
    let saved = result(&mut cmd, code);
    fs::write(path, saved.to_string()).unwrap();
    saved
}

fn audit(path: &Path, model: &Path) -> Command {
    let mut cmd = cli("replay-evidence");
    cmd.arg("--report").arg(path);
    inputs(
        &mut cmd,
        Path::new("spec.json"),
        model,
        Path::new("system.json"),
    );
    cmd
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
fn replay_preserves_success_business_failure_and_refuted_reset() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("report.json");
    let reset = dir.path().join("broken.json");
    let mut model: Value =
        serde_json::from_str(include_str!("../../../examples/refunds/correct.json")).unwrap();
    assert_eq!(model["bindings"][0]["name"], "initial_balance");
    model["bindings"][0]["value"] = json!({"u64": 0});
    fs::write(&reset, model.to_string()).unwrap();

    for (model, code, decision, refuted) in [
        (Path::new("correct.json"), 0, "pass", vec![]),
        (Path::new("double.json"), 1, "fail", vec!["REF-05"]),
        (reset.as_path(), 1, "fail", vec!["REF-01", "IND-BASE"]),
    ] {
        let saved = save(&path, model, code);
        let rows = saved["report"]["results"].as_array().unwrap();
        let failures: Vec<_> = rows
            .iter()
            .filter(|r| r["outcome"] == "refuted")
            .map(|r| r["id"].as_str().unwrap())
            .collect();
        assert_eq!(failures, refuted);
        let checked = result(&mut audit(&path, model), 0);
        assert_eq!(checked["target"], "state_evidence_replay");
        assert_eq!(checked["version"], 1);
        assert_eq!(checked["report_sha256"], digest(&fs::read(&path).unwrap()));
        assert_eq!(checked["saved_decision"], decision);
        assert_eq!(checked["release_authority"], false);
        assert_eq!(checked["inputs_match"], true);
        let nested = &checked["model_audit"];
        assert_eq!(nested["target"], "evidence_replay");
        assert_eq!(nested["saved_decision"], decision);
        assert_eq!(nested["queries_replayed"], 18);
        assert_eq!(nested["witnesses"], "passed");
        assert_eq!(nested["solver_agreement"], "passed");
        assert_eq!(nested["certificate"], "unavailable");
    }
    let output = audit(&path, &reset).output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("no release authority") && text.contains("Saved decision  fail"));
}

#[test]
fn exact_original_inputs_and_query_budget_are_required_before_solver_access() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("report.json");
    let model = Path::new("correct.json");
    let mut saved = save(&path, model, 0);
    let original = [Path::new("spec.json"), model, Path::new("system.json")];
    for index in 0..3 {
        let mut bytes = fs::read(fixtures().join(original[index])).unwrap();
        bytes.push(b'\n');
        let changed = dir.path().join(original[index]);
        fs::write(&changed, bytes).unwrap();
        let mut files = original;
        files[index] = &changed;
        let mut cmd = cli("replay-evidence");
        cmd.arg("--report").arg(&path);
        inputs(&mut cmd, files[0], files[1], files[2]);
        let rejected = result(cmd.env("PATH", ""), 2);
        assert_eq!(
            rejected["inputs_match"],
            false,
            "{}",
            original[index].display()
        );
    }
    result(
        audit(&path, model)
            .args(["--timeout-ms", "5001"])
            .env("PATH", ""),
        2,
    );
    let missing = result(audit(&path, model).env("PATH", ""), 3);
    assert_eq!(missing["release_authority"], false);
    assert_eq!(missing["model_audit"]["exit_code"], 3);

    // The supplied invariant and outer digest agree. Only reconstructing the
    // generated manifest exposes the proof for the previous invariant.
    saved["system"]["invariant"] = json!({"bool":true});
    let replacement = saved["system"].to_string();
    saved["system_sha256"] = json!(digest(replacement.as_bytes()));
    let system = dir.path().join("new-system.json");
    fs::write(&system, replacement).unwrap();
    fs::write(&path, saved.to_string()).unwrap();
    let mut cmd = cli("replay-evidence");
    inputs(&mut cmd, original[0], model, &system);
    result(cmd.arg("--report").arg(&path).env("PATH", ""), 2);
}

#[test]
fn tampered_wrappers_generated_obligations_and_missing_witnesses_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("report.json");
    let model = Path::new("double.json");
    let saved = save(&path, model, 1);
    let reject = |bytes: String| {
        fs::write(&path, bytes).unwrap();
        let checked = result(audit(&path, model).env("PATH", ""), 2);
        assert_eq!(checked["release_authority"], false);
        assert!(checked["diagnostic"].is_string());
    };
    for (field, value) in [
        ("/target", json!("model_only")),
        ("/version", json!(2)),
        ("/exit_code", json!(0)),
        ("/system/approved", json!(false)),
        ("/system/events", json!(["balance"])),
        ("/system/invariant", json!({"bool":true})),
        ("/report/version", json!(2)),
        ("/report/results/4/witness", Value::Null),
        ("/report/results/7/assert", json!({"bool":true})),
        ("/report/results/8/when", json!({"bool":true})),
        ("/report/results/8/queries/1/suffix", json!("(check-sat)")),
    ] {
        let mut forged = saved.clone();
        let slot = forged.pointer_mut(field).unwrap();
        assert_ne!(*slot, value, "{field}");
        *slot = value;
        reject(forged.to_string());
    }
    let mut truncated = saved.clone();
    truncated["report"]["results"].as_array_mut().unwrap().pop();
    reject(truncated.to_string());
    let mut extended = saved.clone();
    extended["unexpected"] = json!(true);
    reject(extended.to_string());
    let duplicate =
        saved
            .to_string()
            .replacen(r#""system":"#, r#""syst\u0065m":null,"system":"#, 1);
    assert_ne!(duplicate, saved.to_string());
    reject(duplicate);
}

#[test]
fn state_mode_excludes_review_flags_and_other_targets_before_io() {
    let model = ["--spec", "s", "--model", "m"];
    let source = ["--spec", "s", "--base", "b", "--candidate", "c"];
    let graph = ["--graph", "g"];
    let contract = ["--contract", "t", "--callee", "a", "--caller", "b"];
    let signature = ["--approval-policy", "p", "--approval-signature", "s"];
    for (target, extra) in [
        (&model[..], &["--baseline-spec", "s"][..]),
        (&model, &["--approval-record", "r"]),
        (&model, &signature),
        (&model, &["--refine"]),
        (&source, &[]),
        (&graph, &[]),
        (&contract, &[]),
    ] {
        let output = cli("replay-evidence")
            .args(["--system", "missing", "--report", "missing"])
            .args(target)
            .args(extra)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{target:?} {extra:?}");
        assert!(output.stdout.is_empty());
    }
}
