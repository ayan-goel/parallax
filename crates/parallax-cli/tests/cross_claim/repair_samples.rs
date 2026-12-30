//! Distinguish the prior failure examples from other samples that can
//! contradict a proof when interpreted on the opposite model.
use super::{fixture, spec};
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn setup(reverse: bool) -> tempfile::TempDir {
    let tmp = fixture();
    let d = tmp.path();
    spec(d, &["A", "D"]);
    let mut rules: Value = serde_json::from_slice(&fs::read(d.join("spec")).unwrap()).unwrap();
    rules["requirements"][0]["assert"] = if reverse {
        json!({"or":[{"not":{"ref":"flag"}},{"not":{"ref":"out"}}]})
    } else {
        json!({"eq":[{"ref":"out"},{"ref":"flag"}]})
    };
    fs::write(d.join("spec"), rules.to_string()).unwrap();
    let model = |v| json!({"version":1,"bindings":[{"name":"out","value":{"bool":v}}]}).to_string();
    fs::write(d.join("old"), model(true)).unwrap();
    if reverse {
        fs::write(d.join("model"), model(false)).unwrap();
    }
    tmp
}

fn check(d: &Path, points: &str, audit: bool, expected: i32) -> Value {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(d).env("PATH", d).args([
        "check-repair",
        "--spec",
        "spec",
        "--model",
        "old",
        "--replacement",
        "model",
    ]);
    fs::write(d.join("assignments"), format!("{points} \n")).unwrap();
    if audit {
        cmd.args(["--audit", "saved"]);
    }
    let out = cmd.output().unwrap();
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        out.status.code(),
        Some(expected),
        "audit={audit}, {:?}",
        report["diagnostic"]
    );
    assert_eq!(report["exit_code"], expected);
    if !audit {
        fs::write(d.join("saved"), report.to_string()).unwrap();
    }
    report
}

#[test]
fn feasibility_only_can_expose_a_false_replacement_proof() {
    let dir = setup(false);
    let points = "true violation false false violation false false false";
    let result = check(dir.path(), points, false, 3);
    assert!(result["diagnoses"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["inputs"]["flag"] == "false" && r["repaired"] == true));
    assert_eq!(result["replacement"]["decision"], "pass");
    assert!(result["diagnostic"]
        .as_str()
        .unwrap()
        .contains("replacement D"));
    check(
        dir.path(),
        "false violation false false violation false false false",
        true,
        3,
    );
}

#[test]
fn a_replacement_sample_can_challenge_a_proof_in_the_original_report() {
    let dir = setup(true);
    let result = check(
        dir.path(),
        "false false violation false true false",
        false,
        3,
    );
    assert!(result["diagnostic"]
        .as_str()
        .unwrap()
        .contains("original A"));
}

#[test]
fn a_new_replay_sample_challenges_a_previous_replacement_proof() {
    let dir = setup(false);
    check(
        dir.path(),
        "false violation false false violation false false false",
        false,
        0,
    );
    let result = check(
        dir.path(),
        "true violation false false violation false false false",
        true,
        3,
    );
    assert_eq!(result["original"]["exit_code"], 0);
    assert_eq!(result["follow_up"]["exit_code"], 0);
}
