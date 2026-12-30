//! Copied approval flags must not reach either the state proof cache or replay.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn setup() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/refunds");
    for path in ["correct.json", "double.json", "spec.json", "system.json"] {
        fs::copy(root.join(path), d.join(path)).unwrap();
    }
    for name in ["spec", "system"] {
        fs::copy(d.join(format!("{name}.json")), d.join(name)).unwrap();
    }
    dir
}

fn command(d: &Path, model: &str, replay: bool) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(d)
        .arg(if replay { "replay-evidence" } else { "induct" })
        .args([
            "--baseline-spec",
            "spec.json",
            "--baseline-system",
            "system.json",
            "--spec",
            "spec",
            "--system",
            "system",
            "--model",
            model,
            "--format",
            "json",
        ]);
    if replay {
        cmd.args(["--report", "saved"]);
    }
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
    let doc: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(doc["exit_code"], code);
    assert_eq!(doc["version"], 1);
    doc
}

#[test]
fn preserve_fresh_and_cached_outcomes_and_recheck_all_nine_claims() {
    let dir = setup();
    let d = dir.path();
    for (model, exit, version) in [
        ("correct.json", 0, 1),
        ("correct.json", 0, 2),
        ("double.json", 1, 2),
    ] {
        let mut cmd = command(d, model, false);
        if version == 2 {
            cmd.args(["--cache-dir", "cache"]);
        }
        let report = run(&mut cmd, exit);
        assert_eq!(report["target"], "reviewed_state");
        assert_eq!(report["review"]["approval_retained"], true);
        assert_eq!(report["verification"]["version"], version);
        assert_eq!(report["verification"]["exit_code"], exit);
        if exit == 1 {
            assert!(
                report["verification"]["report"]["cache"]["reused"]
                    .as_u64()
                    .unwrap()
                    > 0
            );
        }
        fs::write(d.join("saved"), report.to_string()).unwrap();
        let audit = run(&mut command(d, model, true), 0);
        assert_eq!(audit["target"], "reviewed_state_replay");
        assert_eq!(audit["release_authority"], false);
        assert_eq!(
            audit["saved_decision"],
            report["verification"]["report"]["decision"]
        );
        assert_eq!(audit["verification"]["model_audit"]["queries_replayed"], 18);
    }
}

#[test]
fn a_weaker_invariant_or_removed_claim_blocks_cache_access() {
    let dir = setup();
    let d = dir.path();
    let mut system: Value = serde_json::from_slice(&fs::read(d.join("system")).unwrap()).unwrap();
    system["invariant"] = json!({"bool":true});
    fs::write(d.join("system"), system.to_string()).unwrap();
    let mut cmd = command(d, "correct.json", false);
    cmd.args(["--cache-dir", "cache"]);
    let rejected = run(&mut cmd, 2);
    assert!(!d.join("cache").exists());
    assert_eq!(rejected["review"]["system_changes"], json!(["invariant"]));
    assert!(rejected["verification"].is_null());
    fs::write(d.join("saved"), rejected.to_string()).unwrap();
    run(&mut command(d, "correct.json", true), 2);
    let failed = run(cmd.env("PATH", ""), 3);
    assert!(failed["verification"].is_null());
    assert!(!d.join("cache").exists());

    fs::copy(d.join("system.json"), d.join("system")).unwrap();
    let mut spec: Value = serde_json::from_slice(&fs::read(d.join("spec")).unwrap()).unwrap();
    spec["requirements"].as_array_mut().unwrap().remove(4);
    fs::write(d.join("spec"), spec.to_string()).unwrap();
    // Dropping the retry protection would let the faulty model pass. The
    // protected manifest must prevent verification even without a solver.
    let removed = run(
        command(d, "double.json", false)
            .args(["--cache-dir", "cache"])
            .env("PATH", ""),
        2,
    );
    assert!(removed["verification"].is_null());
    assert_eq!(removed["review"]["approval_retained"], false);
    assert!(!d.join("cache").exists());
}

#[test]
fn exact_baseline_review_and_nested_result_are_both_required() {
    let dir = setup();
    let d = dir.path();
    let report = run(&mut command(d, "double.json", false), 1);
    for (pointer, bad) in [
        ("/exit_code", json!(0)),
        ("/review/approval_retained", json!(false)),
        ("/review/before/system_sha256", json!("fake")),
        ("/review/review/claims/0/approval_retained", json!(false)),
        ("/verification/report/results/4/witness", Value::Null),
    ] {
        let mut altered = report.clone();
        let field = altered
            .pointer_mut(pointer)
            .unwrap_or_else(|| panic!("{pointer}"));
        assert_ne!(*field, bad);
        *field = bad;
        fs::write(d.join("saved"), altered.to_string()).unwrap();
        run(command(d, "double.json", true).env("PATH", ""), 2);
    }
    fs::write(d.join("saved"), report.to_string()).unwrap();
    let mut bytes = fs::read(d.join("system.json")).unwrap();
    bytes.push(b' ');
    fs::write(d.join("system.json"), bytes).unwrap();
    run(command(d, "double.json", true).env("PATH", ""), 2);
}

#[test]
fn incomplete_baseline_flags_fail_before_file_access() {
    for mode in ["induct", "replay-evidence"] {
        for flag in ["--baseline-system", "--baseline-spec"] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
            cmd.args([
                mode, "--spec", "s", "--model", "m", "--system", "sys", flag, "missing",
            ]);
            if mode == "replay-evidence" {
                cmd.args(["--report", "missing"]);
            }
            let result = cmd.output().unwrap();
            assert_eq!(result.status.code(), Some(2), "{cmd:?}");
            assert!(result.stdout.is_empty());
        }
    }
}
