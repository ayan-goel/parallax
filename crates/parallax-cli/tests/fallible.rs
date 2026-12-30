//! The same frontend must work without source digests or project-specific selectors.
use serde_json::Value;
use std::{fs, path::PathBuf, process::Command};

fn command(spec: &str, base: &str, candidate: &str) -> Command {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/fallible");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.arg("compare-results")
        .arg("--spec")
        .arg(dir.join(format!("{spec}.json")))
        .arg("--base")
        .arg(dir.join(format!("{base}.rs")))
        .arg("--candidate")
        .arg(dir.join(format!("{candidate}.rs")));
    cmd
}

fn run(cmd: &mut Command, code: i32) -> Value {
    let out = cmd.output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["release_authority"], false);
    assert_eq!(doc["exit_code"], code);
    doc
}

#[test]
fn checked_debit_and_signed_trait_both_compile_and_prove() {
    for (spec, base, candidate, n) in [
        ("debit", "debit", "guarded", 3),
        ("adjust", "adjust", "reordered", 2),
    ] {
        let report = run(&mut command(spec, base, candidate), 0);
        let rows = report["verification"]["results"].as_array().unwrap();
        assert_eq!(rows.len(), n);
        assert!(rows.iter().all(|r| r["outcome"] == "proven"));
        assert_eq!(report["samples"].as_array().unwrap().len(), n);
        assert!(report["compiler"]["version"].is_string());
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("report.json");
        fs::write(&file, serde_json::to_vec(&report).unwrap()).unwrap();
        let audit = run(command(spec, base, candidate).arg("--audit").arg(&file), 0);
        assert_eq!(audit["saved_exit_code"], 0);
        assert_eq!(audit["verification"]["queries_replayed"], 2 * n);
    }
}

#[test]
fn exact_depletion_failure_survives_native_replay_and_tampering_is_rejected() {
    let make = || command("debit", "debit", "regression");
    let report = run(&mut make(), 1);
    let rows = report["verification"]["results"].as_array().unwrap();
    assert_eq!(rows[0]["outcome"], "proven");
    assert_eq!(rows[1]["outcome"], "refuted");
    assert_eq!(rows[2]["outcome"], "proven");
    let witness = &rows[1]["witness"]["inputs"];
    assert_eq!(witness["balance"], witness["amount"]);
    let point = &report["samples"][2];
    assert_eq!(point["inputs"][0], point["inputs"][1]);
    assert_eq!(
        point["observed"],
        serde_json::json!([{"ok":true,"bits":0},{"ok":false,"bits":0}])
    );
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("saved");
    let save = |v: &Value| fs::write(&file, serde_json::to_vec(v).unwrap()).unwrap();
    save(&report);
    let audit = run(make().arg("--audit").arg(&file), 0);
    assert_eq!(audit["saved_exit_code"], 1);
    assert!(audit["compiled_replays"].as_u64().unwrap() >= 4);
    run(
        command("debit", "debit", "guarded")
            .arg("--audit")
            .arg(&file)
            .env("PATH", ""),
        2,
    );
    run(
        make()
            .arg("--audit")
            .arg(&file)
            .args(["--timeout-ms", "1"])
            .env("PATH", ""),
        2,
    );
    for key in [
        "/samples/2/observed/1/ok",
        "/compiler/harness_sha256",
        "/api/signed",
        "/verification/results/1/outcome",
        "/release_authority",
    ] {
        let mut changed = report.clone();
        *changed.pointer_mut(key).unwrap() = Value::from("edited");
        save(&changed);
        let rejected = run(make().arg("--audit").arg(&file), 2);
        assert!(rejected["saved_exit_code"].is_null());
    }
}

#[test]
fn no_proof_credit_when_budget_compiler_or_approval_is_missing() {
    let make = || command("debit", "debit", "guarded");
    let expired = run(make().args(["--timeout-ms", "0"]), 2);
    assert!(expired["compiler"].is_null());
    let dir = tempfile::tempdir().unwrap();
    let temp = dir.path().join("pending.json");
    let draft = include_str!("../../../examples/fallible/debit.json")
        .replace("\"approved\":true", "\"approved\":false");
    fs::write(&temp, draft).unwrap();
    let args: Vec<_> = make().get_args().skip(3).map(|x| x.to_owned()).collect();
    let pending = run(
        Command::new(env!("CARGO_BIN_EXE_parallax"))
            .args(["compare-results", "--spec"])
            .arg(&temp)
            .args(args),
        2,
    );
    assert!(pending["compiler"].is_null());
    assert_eq!(pending["verification"]["decision"], "incomplete");
    #[cfg(unix)]
    {
        let z3 = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|dir| dir.join("z3"))
            .find(|p| p.is_file())
            .unwrap();
        std::os::unix::fs::symlink(z3.canonicalize().unwrap(), dir.path().join("z3")).unwrap();
        let failed = run(make().env("PATH", dir.path()), 3);
        assert_eq!(failed["verification"]["exit_code"], 0);
        assert!(failed["compiler"].is_null());
        assert!(failed["samples"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["observed"].is_null()));
    }
}

#[test]
fn helper_edges_are_bound_to_both_compiled_outcomes_and_cannot_be_downgraded() {
    for (candidate, code) in [("helpers", 0), ("helpers-regression", 1)] {
        let make = || command("debit", "debit", candidate);
        let mut report = run(&mut make(), code);
        assert_eq!(report["version"], 2);
        assert_eq!(report["calls"][0], serde_json::json!([]));
        assert_eq!(report["calls"][1][1]["method"], "remaining");
        assert_eq!(
            report["calls"][1][1]["inputs"],
            serde_json::json!(["balance", "amount"])
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("evidence");
        let save = |doc: &Value| fs::write(&path, serde_json::to_vec(doc).unwrap()).unwrap();
        save(&report);
        assert_eq!(
            run(make().arg("--audit").arg(&path), 0)["saved_exit_code"],
            code
        );
        report["calls"][1][1]["method"] = Value::from("unrelated");
        save(&report);
        run(make().arg("--audit").arg(&path).env("PATH", ""), 2);
        report.as_object_mut().unwrap().remove("calls");
        report["version"] = Value::from(1);
        save(&report);
        run(make().arg("--audit").arg(&path).env("PATH", ""), 2);
    }
}

#[test]
fn wrong_error_code_is_visible_even_when_balance_and_tag_agree() {
    for (candidate, code) in [("transfer-helper", 0), ("transfer-regression", 1)] {
        let make = || command("errors", "transfer", candidate);
        let mut report = run(&mut make(), code);
        assert_eq!(report["version"], 3);
        let rows = &report["verification"]["results"];
        assert_eq!(rows[0]["outcome"], "proven");
        assert_eq!(rows[1]["outcome"], "proven");
        assert_eq!(
            rows[2]["outcome"],
            if code == 1 { "refuted" } else { "proven" }
        );
        if code == 1 {
            assert_eq!(rows[2]["witness"]["inputs"]["amount"], "0");
            assert_eq!(
                report["samples"][3]["observed"],
                serde_json::json!([
                    {"ok":false,"bits":0,"error":1},{"ok":false,"bits":0,"error":2}
                ])
            );
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("report");
        fs::write(&path, serde_json::to_vec(&report).unwrap()).unwrap();
        let audit = run(make().arg("--audit").arg(&path), 0);
        assert_eq!(audit["saved_exit_code"], code);
        assert_eq!(audit["verification"]["queries_replayed"], 6);
        report["api"]["errors"]["codes"]["Zero"] = Value::from(2);
        fs::write(&path, serde_json::to_vec(&report).unwrap()).unwrap();
        run(make().arg("--audit").arg(&path).env("PATH", ""), 2);
    }
}

fn with_trait(candidate: &str) -> Command {
    let mut cmd = command("errors", "contract/original", candidate);
    cmd.arg("--trait-file").arg(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/fallible/contract/lib.rs"),
    );
    cmd
}

#[test]
fn external_trait_compiles_as_an_independent_library_and_audits_exact_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("saved");
    for (candidate, code) in [("contract/proposed", 0), ("contract/regression", 1)] {
        let mut report = run(&mut with_trait(candidate), code);
        assert_eq!(report["version"], 4);
        assert_eq!(report["api"]["interface"], "contract::Transfer");
        assert_eq!(report["compiler"]["external"]["name"], "contract");
        assert_eq!(
            report["compiler"]["external"]["source_sha256"],
            report["trait_sha256"]
        );
        let save = |r: &Value| fs::write(&path, serde_json::to_vec(r).unwrap()).unwrap();
        save(&report);
        let audit = run(with_trait(candidate).arg("--audit").arg(&path), 0);
        assert_eq!(audit["saved_exit_code"], code);
        assert_eq!(audit["verification"]["queries_replayed"], 6);
        let updated = dir.path().join("changed.rs");
        let original = include_str!("../../../examples/fallible/contract/lib.rs");
        fs::write(&updated, format!("{original}\n")).unwrap();
        run(
            command("errors", "contract/original", candidate)
                .arg("--trait-file")
                .arg(&updated)
                .arg("--audit")
                .arg(&path)
                .env("PATH", ""),
            2,
        );
        run(
            command("errors", "contract/original", candidate)
                .arg("--audit")
                .arg(&path)
                .env("PATH", ""),
            2,
        );
        report["compiler"]["external"]["source_sha256"] = Value::from("other");
        save(&report);
        run(with_trait(candidate).arg("--audit").arg(&path), 2);
    }
}
