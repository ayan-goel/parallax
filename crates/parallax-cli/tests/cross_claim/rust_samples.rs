//! Keep the real Rust compiler. Only Z3 is replaced, with deliberately
//! inconsistent answers on an edited comparison that exchanges the failure.
use super::fixture;
use serde_json::{json, Value};
use std::{env, fs, path::Path, process::Command};

fn setup() -> tempfile::TempDir {
    let dir = fixture();
    let d = dir.path();
    fs::write(
        d.join("spec"),
        json!({
            "version":1,"scope":"Synthetic return-value test",
            "inputs":[{"name":"x","type":"u64"}],
            "outputs":[{"name":"old","type":"u64"},{"name":"new","type":"u64"}],
            "requirements":[{"id":"ZERO","revision":1,"description":"Always return zero",
                "required":true,"approved":true,"assert":{"eq":[{"ref":"new"},{"u64":0}]}}]
        })
        .to_string(),
    )
    .unwrap();
    fs::write(d.join("base"), "pub fn price(_x:u64)->u64 { 0 }").unwrap();
    fs::write(
        d.join("candidate"),
        "pub fn price(x:u64)->u64 { if x >= 1 { 1 } else { 0 } }",
    )
    .unwrap();
    fs::write(
        d.join("reply"),
        json!({"version":1,"explanation":"Try reversing the threshold.",
        "threshold_index":0,"operator":"<"})
        .to_string(),
    )
    .unwrap();
    dir
}

fn run(d: &Path, points: &str, audit: bool, expected: i32) -> Value {
    fs::write(d.join("assignments"), format!("{points} \n")).unwrap();
    let path = env::var_os("PATH").unwrap();
    let paths = std::iter::once(d.to_path_buf()).chain(env::split_paths(&path));
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(d)
        .env("PATH", env::join_paths(paths).unwrap())
        .args([
            "advise-rust",
            "--spec",
            "spec",
            "--base",
            "base",
            "--candidate",
            "candidate",
            "--id",
            "ZERO",
            "--recorded",
            "reply",
        ]);
    if audit {
        cmd.args(["--audit", "saved"]);
    }
    let out = cmd.output().unwrap();
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        out.status.code(),
        Some(expected),
        "{:?}",
        report["diagnostic"]
    );
    assert_eq!(report["exit_code"], expected);
    if !audit {
        fs::write(d.join("saved"), out.stdout).unwrap();
    }
    report
}

#[test]
fn original_compiled_feasibility_can_disprove_the_edit() {
    let dir = setup();
    let report = run(dir.path(), "0 violation 1 1", false, 3);
    assert_eq!(report["original"]["replays"][0]["observed"], json!([0, 0]));
    assert_eq!(report["replacement"]["decision"], "pass");
    assert!(report["diagnostic"]
        .as_str()
        .unwrap()
        .contains("contradicts proof of ZERO"));
}

#[test]
fn alternate_replay_input_can_disprove_an_apparently_successful_repair() {
    let dir = setup();
    // All saved inputs are 1, where the new candidate really returns 0.
    // The replay's original feasibility assignment alone supplies x = 0.
    let saved = run(dir.path(), "1 violation 1 1", false, 0);
    assert_eq!(saved["witnesses"][0]["resolved"], true);
    let report = run(dir.path(), "0 violation 1 1", true, 3);
    assert_eq!(report["original"]["exit_code"], 0);
    assert_eq!(report["replacement"]["exit_code"], 0);
    assert!(report["diagnostic"]
        .as_str()
        .unwrap()
        .contains("contradicts proof of ZERO"));
}

#[test]
fn a_new_candidate_sample_can_disprove_an_old_unrelated_proof() {
    let dir = setup();
    let d = dir.path();
    let mut spec: Value = serde_json::from_slice(&fs::read(d.join("spec")).unwrap()).unwrap();
    // The correct edit returns one below the boundary and zero above it.
    // Only the new comparison observes zero, where the old BONUS claim fails.
    spec["requirements"][0]["assert"] = json!({"or":[
        {"eq":[{"ref":"x"},{"u64":0}]},{"eq":[{"ref":"new"},{"u64":0}]}]});
    spec["requirements"].as_array_mut().unwrap().push(json!({
        "id":"BONUS","revision":1,"required":true,"approved":true,
        "description":"Return one at zero.","assert":{"or":[
            {"lt":[{"u64":0},{"ref":"x"}]}, {"eq":[{"ref":"new"},{"u64":1}]}
        ]}
    }));
    fs::write(d.join("spec"), spec.to_string()).unwrap();
    let report = run(d, "1 violation 1 1 0 0", false, 3);
    assert_eq!(report["original"]["results"][1]["outcome"], "proven");
    assert_eq!(report["replacement"]["decision"], "pass");
    assert!(report["diagnostic"]
        .as_str()
        .unwrap()
        .contains("contradicts proof of BONUS"));
}
