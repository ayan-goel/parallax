//! Reproduce two cold cache misses with the same obligation and solver identity.
#![cfg(unix)]
use serde_json::Value;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

fn inputs(dir: &Path) {
    let mut spec: Value =
        serde_json::from_str(include_str!("../../../examples/fees/spec.json")).unwrap();
    spec["requirements"].as_array_mut().unwrap().truncate(1);
    fs::write(dir.join("spec.json"), serde_json::to_vec(&spec).unwrap()).unwrap();
    // Distinct file identities let us check which participant supplied each result.
    let model = include_str!("../../../examples/fees/correct.json");
    fs::write(dir.join("first.json"), model).unwrap();
    fs::write(dir.join("second.json"), format!("{model}\n")).unwrap();
    let script = r#"#!/bin/sh
if [ "$1" = "-version" ]; then echo 'Z3 version cold-test'; exit 0; fi
status="$FEASIBILITY"
while read -r line; do
  case "$line" in
    "(assert (or (not ok"*) status=unsat ;;
    "(check-sat)")
      if [ "$PAUSE" = yes ]; then
        : > ready
        n=0
        while [ ! -f release ]; do
          n=$((n+1))
          if [ "$n" -gt 500 ]; then exit 1; fi
          /bin/sleep 0.02
        done
      fi
      echo "$status"
      if [ "$status" = sat ]; then
        read -r request
        echo '((i0 10000) (i1 100000000) (i2 true))'
      fi
      exit 0 ;;
  esac
done
exit 1
"#;
    let z3 = dir.join("z3");
    fs::write(&z3, script).unwrap();
    fs::set_permissions(z3, fs::Permissions::from_mode(0o700)).unwrap();
}

fn start(dir: &Path, feasibility: &str, pause: bool, force: bool) -> Child {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(dir)
        .env("PATH", dir)
        .env("PAUSE", if pause { "yes" } else { "no" })
        .env("FEASIBILITY", feasibility)
        .args([
            "verify",
            "--cache-dir",
            "cache",
            "--format",
            "json",
            "--timeout-ms",
            "15000",
            "--spec",
            "spec.json",
            "--model",
            if pause { "second.json" } else { "first.json" },
        ])
        .stdout(Stdio::piped());
    if force {
        cmd.arg("--fresh");
    }
    cmd.spawn().unwrap()
}

fn finish(child: Child) -> Value {
    let out = child.wait_with_output().unwrap();
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["exit_code"], out.status.code().unwrap());
    report
}

fn overlap(dir: &Path, first: &str, second: &str) -> (Value, Value) {
    inputs(dir);
    // Stop the second publisher *after* lookup and before its first solver answer.
    // The first publisher then runs to completion against an empty proof store.
    let mut delayed = start(dir, second, true, false);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !dir.join("ready").exists() {
        assert!(
            delayed.try_wait().unwrap().is_none(),
            "delayed process exited before solver barrier"
        );
        assert!(
            Instant::now() < deadline,
            "solver did not reach cold-miss barrier"
        );
        sleep(Duration::from_millis(10));
    }
    let a = finish(start(dir, first, false, false));
    fs::write(dir.join("release"), b"").unwrap();
    let b = finish(delayed);
    for report in [&a, &b] {
        assert_eq!(report["cache"]["reused"], 0);
        assert!(report["cache"]["solver_calls"].as_u64().unwrap() > 0);
    }
    assert_ne!(a["model_sha256"], b["model_sha256"]);
    assert_eq!(
        a["results"][0]["cache"]["key"],
        b["results"][0]["cache"]["key"]
    );
    (a, b)
}

fn conflict(first: &str, second: &str, expected: i32) {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = overlap(dir.path(), first, second);
    assert_eq!(a["exit_code"], expected);
    assert_eq!(b["exit_code"], 3);
    let key = b["results"][0]["cache"]["key"].as_str().unwrap();
    let marker = dir.path().join("cache").join(format!("{key}.quarantine"));
    let prior: Value = serde_json::from_slice(&fs::read(marker).unwrap()).unwrap();
    assert_eq!(prior["prior_model_sha256"], a["model_sha256"]);
    assert_eq!(prior["model_sha256"], b["model_sha256"]);
    for force in [false, true] {
        let denied = finish(start(dir.path(), "sat", false, force));
        assert_eq!(denied["exit_code"], 3);
        assert_eq!(denied["cache"]["solver_calls"], 0);
        assert_eq!(denied["cache"]["reused"], 0);
    }
}

#[test]
fn cold_proof_then_infeasible_guard_quarantines() {
    conflict("sat", "unsat", 0);
}

#[test]
fn cold_infeasible_guard_then_proof_quarantines() {
    conflict("unsat", "sat", 2);
}

#[test]
fn agreeing_cold_proofs_remain_reusable() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = overlap(dir.path(), "sat", "sat");
    assert_eq!(a["exit_code"], 0);
    assert_eq!(b["exit_code"], 0);
    let hit = finish(start(dir.path(), "sat", false, false));
    assert_eq!(hit["exit_code"], 0);
    assert_eq!(hit["cache"]["reused"], 1);
}

#[test]
fn an_invalid_assignment_is_ineligible_even_inside_an_intact_envelope() {
    use sha2::{Digest, Sha256};
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    inputs(dir);
    let initial = finish(start(dir, "sat", false, false));
    let key = initial["results"][0]["cache"]["key"].as_str().unwrap();
    let path = dir.join("cache").join(format!("{key}.json"));
    let mut envelope: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let mut proof: Value = serde_json::from_str(envelope["payload"].as_str().unwrap()).unwrap();
    // An empty vector cannot activate this three-input guard.
    proof["assignment"] = serde_json::json!([]);
    let payload = serde_json::to_string(&proof).unwrap();
    let checksum = Sha256::new()
        .chain_update(1u32.to_be_bytes())
        .chain_update(key)
        .chain_update(&payload)
        .finalize();
    envelope["payload"] = payload.into();
    envelope["checksum"] = format!("{checksum:x}").into();
    fs::write(&path, serde_json::to_vec(&envelope).unwrap()).unwrap();
    for _ in 0..2 {
        let invalid = finish(start(dir, "unsat", false, false));
        assert_eq!(invalid["exit_code"], 2);
        assert_eq!(invalid["cache"]["solver_calls"], 1);
        assert_eq!(invalid["cache"]["reused"], 0);
    }
    assert!(!path.with_extension("quarantine").exists());
}

#[test]
fn oversized_file_recovers_after_a_fresh_check() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    inputs(dir);
    let initial = finish(start(dir, "sat", false, false));
    let key = initial["results"][0]["cache"]["key"].as_str().unwrap();
    let path = dir.join("cache").join(format!("{key}.json"));
    fs::OpenOptions::new()
        .write(true)
        .open(path)
        .unwrap()
        .set_len(8 * 1024 * 1024 + 1)
        .unwrap();
    let repaired = finish(start(dir, "sat", false, false));
    assert_eq!(repaired["cache"]["solver_calls"], 2);
    assert_eq!(
        finish(start(dir, "sat", false, false))["cache"]["reused"],
        1
    );
}
