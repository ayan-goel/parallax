//! Compare every isolated claim to a fresh induction before crediting reuse.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn cli(mode: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/receipt-retirement"),
    )
    .arg(mode);
    cmd
}

fn inputs(mode: &str, model: &str, system: impl AsRef<Path>) -> Command {
    let mut cmd = cli(mode);
    cmd.args(["--spec", "spec.json", "--model", model, "--system"])
        .arg(system.as_ref());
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
    let report: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{cmd:?}: {}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(report["exit_code"], code);
    report
}

fn check(model: &str, cache: &Path, force: bool, exit: i32, hits: usize) -> Value {
    let mut cmd = inputs("induct", model, "system.json");
    cmd.args(["--format", "json"]);
    let ordinary = run(&mut cmd, exit);
    assert_eq!(ordinary["version"], 1);
    cmd.arg("--cache-dir").arg(cache);
    if force {
        cmd.arg("--fresh");
    }
    let cached = run(&mut cmd, exit);
    assert_eq!(cached["version"], 2);
    for key in ["system_sha256", "system", "original_spec_sha256", "target"] {
        assert_eq!(ordinary[key], cached[key]);
    }
    let report = &cached["report"];
    assert_eq!(report["version"], 2);
    assert_eq!(report["cache"]["forced_fresh"], force);
    assert_eq!(report["cache"]["reused"], hits);
    assert_eq!(report["cache"]["solver_calls"], 2 * (11 - hits));
    assert_eq!(report["results"].as_array().unwrap().len(), 11);
    for (row, fresh) in report["results"]
        .as_array()
        .unwrap()
        .iter()
        .zip(ordinary["report"]["results"].as_array().unwrap())
    {
        for key in ["id", "revision", "assert", "when", "approved", "outcome"] {
            assert_eq!(row[key], fresh[key]);
        }
        if row["cache"]["reused"] == true {
            assert_eq!(row["outcome"], "proven");
            assert_eq!(row["cache"]["solver_calls"], 0);
        }
    }
    cached
}

#[test]
fn preserve_regressions_and_recheck_every_saved_query_without_the_store() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("proofs");
    check("safe.json", &cache, false, 0, 0);
    check("safe.json", &cache, false, 0, 11);
    let report = check("closed-only.json", &cache, false, 1, 9);
    check("closed-only.json", &cache, false, 1, 9);
    check("closed-only.json", &cache, true, 1, 0);
    let rows = &report["report"]["results"];
    assert_eq!(rows[4]["cache"]["reused"], false);
    assert_eq!(rows[9]["cache"]["reused"], true);
    assert_eq!(rows[10]["cache"]["reused"], false);
    fs::rename(&cache, dir.path().join("unavailable")).unwrap();
    let file = dir.path().join("evidence");
    fs::write(&file, report.to_string()).unwrap();
    let mut audit = inputs("replay-evidence", "closed-only.json", "system.json");
    audit.args(["--format", "json", "--report"]).arg(&file);
    let result = run(&mut audit, 0);
    assert_eq!(result["saved_decision"], "fail");
    assert_eq!(result["model_audit"]["queries_replayed"], 22);
    assert!(!cache.exists());
    for (path, bad) in [
        ("/version", json!(1)),
        ("/report/version", json!(1)),
        ("/report/results/9/cache/key", json!("fake")),
        ("/report/cache/reused", json!(11)),
    ] {
        let mut altered = report.clone();
        *altered.pointer_mut(path).unwrap() = bad;
        fs::write(&file, altered.to_string()).unwrap();
        run(audit.env("PATH", ""), 2);
    }
}

#[test]
fn never_reuse_across_system_identity_changes_or_unapproved_obligations() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("proofs");
    let system = dir.path().join("description");
    let bytes = include_str!("../../../examples/receipt-retirement/system.json");
    let first = check("safe.json", &cache, false, 0, 0);
    fs::write(&system, format!("{bytes}\n")).unwrap();
    let mut cmd = inputs("induct", "safe.json", &system);
    cmd.args(["--format", "json", "--cache-dir"]).arg(&cache);
    let next = run(&mut cmd, 0);
    assert_eq!(
        first["report"]["spec_sha256"],
        next["report"]["spec_sha256"]
    );
    assert_ne!(first["system_sha256"], next["system_sha256"]);
    assert_eq!(next["report"]["cache"]["reused"], 0);
    let file = dir.path().join("rebound");
    let mut rebound = first.clone();
    rebound["system_sha256"] = next["system_sha256"].clone();
    fs::write(&file, rebound.to_string()).unwrap();
    run(
        inputs("replay-evidence", "safe.json", &system)
            .args(["--format", "json", "--report"])
            .arg(&file)
            .env("PATH", ""),
        2,
    );
    let mut draft: Value = serde_json::from_str(bytes).unwrap();
    draft["approved"] = json!(false);
    fs::write(&system, draft.to_string()).unwrap();
    let init = run(&mut cmd, 2);
    assert_eq!(init["report"]["cache"]["reused"], 0);
    let warm = run(&mut cmd, 2);
    assert_eq!(warm["report"]["cache"]["reused"], 9);
    for i in [9, 10] {
        assert_eq!(warm["report"]["results"][i]["cache"]["reused"], false);
    }
    let expired = run(cmd.args(["--timeout-ms", "0"]), 2);
    assert_eq!(expired["report"]["cache"]["reused"], 0);
    assert_eq!(expired["report"]["cache"]["solver_calls"], 0);
}

#[test]
fn force_requires_store_selection_before_any_file_access() {
    let out = inputs("induct", "absent", "absent")
        .arg("--fresh")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--cache-dir"));
}

#[test]
fn plain_model_proofs_do_not_populate_the_state_store_namespace() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("cache");
    let expanded = dir.path().join("expanded");
    let spec = include_bytes!("../../../examples/receipt-retirement/spec.json");
    let system = include_bytes!("../../../examples/receipt-retirement/system.json");
    fs::write(
        &expanded,
        parallax_engine::system::obligations(spec, system).unwrap(),
    )
    .unwrap();
    let ordinary = run(
        cli("verify")
            .arg("--spec")
            .arg(&expanded)
            .args(["--model", "safe.json", "--format", "json", "--cache-dir"])
            .arg(&store),
        0,
    );
    let state = check("safe.json", &store, false, 0, 0);
    assert_eq!(ordinary["spec_sha256"], state["report"]["spec_sha256"]);
    for i in 0..11 {
        assert_ne!(
            ordinary["results"][i]["cache"]["key"],
            state["report"]["results"][i]["cache"]["key"]
        );
    }
    let plain = dir.path().join("plain");
    fs::write(&plain, state["report"].to_string()).unwrap();
    run(
        cli("replay-evidence")
            .arg("--spec")
            .arg(&expanded)
            .args(["--model", "safe.json", "--format", "json", "--report"])
            .arg(&plain)
            .env("PATH", ""),
        2,
    );
    let mut substituted = state;
    substituted["report"] = ordinary;
    fs::write(&plain, substituted.to_string()).unwrap();
    run(
        inputs("replay-evidence", "safe.json", "system.json")
            .args(["--format", "json", "--report"])
            .arg(&plain)
            .env("PATH", ""),
        2,
    );
}

#[test]
fn archived_hits_require_fresh_replay_and_a_settings_boundary() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("cache");
    let history = dir.path().join("history");
    let file = dir.path().join("report");
    let mut timeline = cli("history");
    timeline
        .args(["replay", "--include-state", "--dir"])
        .arg(&history);
    for (label, model, exit) in [
        ("initial", "safe.json", 0),
        ("bad", "closed-only.json", 1),
        ("fixed", "safe.json", 0),
        ("plain", "safe.json", 0),
    ] {
        let mut cmd = inputs("induct", model, "system.json");
        if label != "plain" {
            cmd.arg("--cache-dir").arg(&store);
        }
        let report = run(cmd.args(["--format", "json"]), exit);
        if label == "fixed" {
            assert_eq!(report["report"]["cache"]["reused"], 11);
        }
        fs::write(&file, report.to_string()).unwrap();
        let receipt = run(
            cli("history")
                .args(["archive", "--dir"])
                .arg(&history)
                .args([
                    "--spec",
                    "spec.json",
                    "--model",
                    model,
                    "--system",
                    "system.json",
                    "--revision",
                    label,
                    "--report",
                ])
                .arg(&file),
            0,
        );
        assert_eq!(receipt["audit"]["model_audit"]["queries_replayed"], 22);
        timeline.args(["--revision", label]);
    }
    fs::rename(&store, dir.path().join("offline")).unwrap();
    let report = run(&mut timeline, 0);
    let rows = &report["entries"];
    assert_eq!(rows[1]["change"], "regression");
    assert_eq!(rows[2]["change"], "fix");
    assert_eq!(rows[2]["resolved"], json!(["IND-STEP", "RET-05"]));
    assert_eq!(rows[3]["change"], "settings_changed");
    assert!(!store.exists());
}
