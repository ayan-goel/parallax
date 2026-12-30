//! End-to-end audits of actual Z3 and rustc evidence, including a saved failure.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn cli(cmd: &str, candidate: impl AsRef<Path>) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_parallax"));
    c.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fees"))
        .args([
            cmd,
            "--spec",
            "spec.json",
            "--base",
            "before.rs",
            "--candidate",
        ])
        .arg(candidate.as_ref());
    c
}

fn audit(path: &Path, candidate: impl AsRef<Path>) -> Command {
    let mut c = cli("replay-evidence", candidate);
    c.arg("--report").arg(path);
    c
}

fn result(cmd: &mut Command, code: i32) -> Value {
    let output = cmd.args(["--format", "json"]).output().unwrap();
    let data: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(output.status.code(), Some(code), "{data}");
    assert_eq!(data["exit_code"], code);
    data
}

#[test]
fn compiled_pass_and_refutation_replay_without_changing_decisions() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("pair.json");
    for (candidate, code, decision, count) in
        [("after.rs", 0, "pass", 5), ("threshold.rs", 1, "fail", 6)]
    {
        let saved = result(&mut cli("compare", candidate), code);
        fs::write(&file, serde_json::to_vec(&saved).unwrap()).unwrap();
        let checked = result(&mut audit(&file, candidate), 0);
        assert_eq!(checked["target"], "source_evidence_replay");
        assert_eq!(checked["version"], 1);
        assert_eq!(checked["saved_decision"], decision);
        assert_eq!(checked["release_authority"], false);
        assert_eq!(checked["inputs_match"], true);
        assert_eq!(checked["integrity"], "passed");
        assert_eq!(checked["compiler_agreement"], "passed");
        assert_eq!(checked["compiled_replays"], count);
        let model = &checked["model_audit"];
        assert_eq!(model["saved_decision"], decision);
        assert_eq!(model["solver_agreement"], "passed");
        assert_eq!(model["queries_replayed"], 10);
        assert_eq!(model["certificate"], "unavailable");
    }
    let run = audit(&file, "threshold.rs").output().unwrap();
    assert!(run.status.success());
    let text = String::from_utf8(run.stdout).unwrap();
    for label in [
        "no release authority",
        "Saved decision  fail",
        "6 compiled replays",
        "10 queries replayed",
    ] {
        assert!(text.contains(label), "{text}");
    }
}

#[test]
fn source_bytes_settings_and_wrappers_are_bound_before_compilation() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("pair.json");
    let candidate = "threshold.rs";
    let saved = result(&mut cli("compare", candidate), 1);
    fs::write(&file, serde_json::to_vec(&saved).unwrap()).unwrap();
    let changed = dir.path().join(candidate);
    fs::write(
        &changed,
        concat!(include_str!("../../../examples/fees/threshold.rs"), "\n"),
    )
    .unwrap();
    let mismatch = result(audit(&file, &changed).env("PATH", ""), 2);
    assert_eq!(mismatch["inputs_match"], false);
    assert!(mismatch["model_audit"].is_null());
    let budget = result(audit(&file, candidate).args(["--timeout-ms", "5001"]), 2);
    assert_eq!(budget["model_audit"]["queries_replayed"], 0);

    for (field, value) in [
        ("/frontend_version", json!("unknown")),
        ("/candidate/start_line", json!(30)),
        ("/base/sha256", json!("different")),
        ("/model/bindings/0/value", json!({"u64": 1})),
        ("/report/version", json!(2)),
        ("/report/results/0/queries/0/suffix", json!("(check-sat)")),
        ("/report/results/0/witness", Value::Null),
    ] {
        let mut forged = saved.clone();
        *forged.pointer_mut(field).unwrap() = value;
        fs::write(&file, forged.to_string()).unwrap();
        let rejected = result(audit(&file, candidate).env("PATH", ""), 2);
        assert_eq!(rejected["compiled_replays"], 0, "{field}");
    }
    let reviewed = result(
        cli("compare", candidate).args(["--baseline-spec", "spec.json"]),
        1,
    );
    fs::write(&file, reviewed.to_string()).unwrap();
    assert!(result(&mut audit(&file, candidate), 2)["model_audit"].is_null());

    // Even two different spellings of the same key must not collapse on parse.
    let duplicate = saved.to_string().replacen(
        r#""candidate":"#,
        r#""cand\u0069date":null,"candidate":"#,
        1,
    );
    fs::write(&file, duplicate).unwrap();
    assert!(result(&mut audit(&file, candidate), 2)["model_audit"].is_null());
}

#[test]
fn a_valid_nested_proof_does_not_cover_forged_source_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("pair.json");
    let candidate = "threshold.rs";
    let saved = result(&mut cli("compare", candidate), 1);
    for (field, value) in [
        ("/decision", json!("pass")),
        ("/results/0/outcome", json!("proven")),
        ("/replays/1/observed", json!([10, 10])),
        ("/replays/1/inputs/amount", json!("0")),
        ("/replays/0/purpose", json!("violation")),
        ("/compiler/flags/0", json!("--version")),
        ("/compiler/harness_sha256", json!("wrong")),
        ("/compiler/version", json!("unknown compiler")),
    ] {
        let mut forged = saved.clone();
        *forged.pointer_mut(field).unwrap() = value;
        fs::write(&file, forged.to_string()).unwrap();
        let rejected = result(&mut audit(&file, candidate), 2);
        assert_eq!(rejected["integrity"], "failed", "{field}");
        assert_eq!(rejected["release_authority"], false);
        assert_ne!(rejected["compiler_agreement"], "passed");
    }
}

#[cfg(unix)]
#[test]
fn missing_compiler_is_an_execution_failure_after_solver_agreement() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("pair.json");
    let saved = result(&mut cli("compare", "after.rs"), 0);
    fs::write(&file, saved.to_string()).unwrap();
    let solver = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|p| p.join("z3"))
        .find(|p| p.is_file())
        .unwrap();
    std::os::unix::fs::symlink(solver.canonicalize().unwrap(), dir.path().join("z3")).unwrap();
    let checked = result(audit(&file, "after.rs").env("PATH", dir.path()), 3);
    assert_eq!(checked["model_audit"]["solver_agreement"], "passed");
    assert_eq!(checked["compiled_replays"], 0);
    assert_eq!(checked["compiler_agreement"], "not_checked");
    assert_eq!(checked["release_authority"], false);
}
