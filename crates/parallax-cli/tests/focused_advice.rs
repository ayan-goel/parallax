//! Filter the existing operator surface using one concrete input, then
//! challenge the resulting suggestion against the entire frozen manifest.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

const CHAIN: &str = include_str!("../../../examples/fees/chained.rs");

fn command(d: &Path, id: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fees"))
        .args([
            "advise-rust",
            "--spec",
            "spec.json",
            "--base",
            "before.rs",
            "--candidate",
        ])
        .arg(d.join("candidate.rs"))
        .args(["--id", id]);
    cmd
}

fn run(cmd: &mut Command, code: i32) -> Value {
    let output = cmd.output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(result["release_authority"], false);
    assert_eq!(result["exit_code"], code);
    result
}

fn input(request: &Value) -> Value {
    let prompt = request["prompt"].as_str().unwrap();
    serde_json::from_str(prompt.lines().last().unwrap()).unwrap()
}

#[test]
fn preserve_indices_even_when_the_first_guard_is_irrelevant() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let broken = CHAIN.replace("amount < 40", "amount <= 40");
    fs::write(d.join("candidate.rs"), &broken).unwrap();
    let mut cmd = command(d, "FEE-02");
    cmd.arg("--session").arg(d);
    let ordinary = run(&mut cmd, 2);
    assert!(input(&ordinary).get("options").is_none());
    let request = run(cmd.arg("--focus-witness"), 2);
    assert_ne!(ordinary["response_file"], request["response_file"]);
    let data = input(&request);
    assert_eq!(data["thresholds"].as_array().unwrap().len(), 3);
    // Both changing the first test and changing the amount test can change
    // control flow at 40 cents. The third comparison was never reached.
    assert_eq!(data["threshold_results"], json!([true, true, null]));
    assert_eq!(data["options"][1], json!(["<", ">", "!="]));
    assert_eq!(data["options"][2], json!([]));
    let path = d.join(request["response_file"].as_str().unwrap());
    for (site, operator) in [(2, "<"), (1, "=="), (1, "<")] {
        let reply = json!({"version":1,"threshold_index":site,"operator":operator,"explanation":"Check the first whole cent."});
        fs::write(&path, reply.to_string()).unwrap();
        let allowed = site == 1 && operator == "<";
        let checked = run(&mut cmd, if allowed { 0 } else { 2 });
        if allowed {
            assert_eq!(checked["replacement"]["decision"], "pass");
            assert_eq!(checked["witnesses"][0]["resolved"], true);
        } else {
            assert!(checked["replacement"].is_null());
            assert!(checked["edit"].is_null());
            assert_eq!(checked["advice"], reply);
        }
    }
    assert_eq!(fs::read_to_string(d.join("candidate.rs")).unwrap(), broken);
}

#[test]
fn no_operator_can_repair_identical_arms_so_skip_provider_access() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let broken = include_str!("../../../examples/fees/after.rs").replace("250", "290");
    fs::write(d.join("candidate.rs"), broken).unwrap();
    let mode = ["--session", "nonexistent"];
    let result = run(command(d, "FEE-02").arg("--focus-witness").args(mode), 2);
    assert_eq!(result["target"], "rust_advice");
    assert_eq!(result["original"]["decision"], "fail");
    assert!(result["diagnostic"]
        .as_str()
        .unwrap()
        .contains("no comparison edit"));
    assert!(result["advice"].is_null());
}

#[test]
fn passing_one_input_cannot_hide_new_failures() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    fs::write(
        d.join("candidate.rs"),
        include_str!("../../../examples/fees/threshold.rs"),
    )
    .unwrap();
    let mut cmd = command(d, "FEE-01");
    cmd.args(["--focus-witness", "--session"]).arg(d);
    let request = run(&mut cmd, 2);
    let options = &input(&request)["options"][0];
    assert_eq!(options, &json!(["<", ">", "!="]));
    let reply =
        json!({"version":1,"threshold_index":0,"operator":"<","explanation":"Wrong elsewhere."});
    fs::write(
        d.join(request["response_file"].as_str().unwrap()),
        reply.to_string(),
    )
    .unwrap();
    let failed = run(&mut cmd, 1);
    assert_eq!(failed["witnesses"][0]["resolved"], true);
    assert_eq!(failed["replacement"]["decision"], "fail");
}

#[test]
fn cannot_reinterpret_existing_recordings() {
    let output = command(Path::new("missing"), "FEE-01")
        .args(["--focus-witness", "--recorded", "missing"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}
