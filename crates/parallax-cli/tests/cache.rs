#![cfg(unix)]
use serde_json::Value;
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

fn mock(dir: &Path, version: &str, feasibility: &str, violation: &str) {
    // Use one fixed assignment at the exact threshold. It satisfies the
    // preservation guard and exposes the faulty model's mismatched fee.
    let script = format!(
        r#"#!/bin/sh
if [ "$1" = "-version" ]; then echo 'Z3 version {version}';exit 0;fi
status={feasibility}
while read -r line; do
  case "$line" in
    "(assert (or (not ok"*) status={violation} ;;
    "(check-sat)")
       echo "$status"
       if [ "$status" = sat ]; then
          read -r request
          echo '((i0 10000) (i1 100000000) (i2 true))'
       fi
       exit 0 ;;
  esac
done
exit 1
"#
    );
    fs::write(dir.join("z3"), script).unwrap();
    fs::set_permissions(dir.join("z3"), fs::Permissions::from_mode(0o700)).unwrap();
}

fn run(dir: &Path, model: &str, fresh: bool) -> Value {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fees");
    let mut spec: Value =
        serde_json::from_slice(&fs::read(examples.join("spec.json")).unwrap()).unwrap();
    spec["requirements"].as_array_mut().unwrap().truncate(1);
    fs::write(dir.join("spec.json"), serde_json::to_vec(&spec).unwrap()).unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(dir)
        .env("PATH", dir)
        .args([
            "verify",
            "--cache-dir",
            "cache",
            "--format",
            "json",
            "--spec",
            "spec.json",
            "--model",
        ])
        .arg(examples.join(model));
    if fresh {
        cmd.arg("--fresh");
    }
    let result = cmd.output().unwrap();
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["exit_code"], result.status.code().unwrap());
    report
}

#[test]
fn no_proof_when_feasibility_itself_reveals_a_break() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    mock(dir, "a", "sat", "unsat");
    let report = run(dir, "threshold.json", false);
    assert_eq!(report["exit_code"], 3);
    assert_eq!(report["results"][0]["witness"]["outputs"]["old_fee"], "290");
    assert_eq!(run(dir, "threshold.json", false)["cache"]["reused"], 0);
}

#[test]
fn fresh_conflicts_quarantine_evidence_and_version_changes_miss() {
    for (first, second) in [("unsat", "unsat"), ("sat", "sat")] {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        mock(dir, "a", "sat", "unsat");
        assert_eq!(run(dir, "correct.json", false)["exit_code"], 0);
        assert_eq!(run(dir, "correct.json", false)["cache"]["reused"], 1);
        mock(dir, "b", "sat", "unsat");
        assert_eq!(run(dir, "correct.json", false)["cache"]["reused"], 0);
        mock(dir, "a", first, second);
        let conflict = run(dir, "correct.json", true);
        assert_eq!(conflict["exit_code"], 3);
        let key = conflict["results"][0]["cache"]["key"].as_str().unwrap();
        let marker = dir.join("cache").join(format!("{key}.quarantine"));
        let prior: Value = serde_json::from_slice(&fs::read(&marker).unwrap()).unwrap();
        assert_eq!(prior["key"], key);
        assert_eq!(prior["prior_spec_sha256"], conflict["spec_sha256"]);
        assert_eq!(prior["prior_model_sha256"], conflict["model_sha256"]);
        // Even a previously convincing solver response cannot restore this key.
        mock(dir, "a", "sat", "unsat");
        for force in [false, true] {
            let denied = run(dir, "correct.json", force);
            assert_eq!(denied["exit_code"], 3);
            assert_eq!(denied["cache"]["reused"], 0);
            assert_eq!(denied["cache"]["solver_calls"], 0);
            assert!(denied["results"][0]["reason"]
                .as_str()
                .unwrap()
                .contains("quarantined"));
        }
        mock(dir, "b", "sat", "unsat");
        assert_eq!(run(dir, "correct.json", false)["cache"]["reused"], 1);
        fs::remove_file(dir.join("z3")).unwrap();
        assert_eq!(run(dir, "correct.json", false)["exit_code"], 3);
    }
}
