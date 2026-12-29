use serde_json::{json, Value};
use std::{path::Path, process::Command};

fn cli(kind: &str, candidate: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fees"));
    cmd.args([
        kind,
        "--spec",
        "spec.json",
        "--base",
        "before.rs",
        "--candidate",
        candidate,
    ]);
    cmd
}

fn result(command: &mut Command, expected: i32) -> Value {
    let output = command.output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(expected),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn compiled_counterexample_round_trips_and_the_fixed_example_reproduces() {
    let data = result(
        cli("compare", "threshold.rs").args(["--format", "json", "--baseline-spec", "spec.json"]),
        1,
    );
    assert_eq!(data["review"]["exit_code"], 0);
    assert_eq!(data["target"], "restricted_rust");
    let point = data["replays"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["purpose"] == "violation")
        .unwrap();
    let value = result(
        cli("replay", "threshold.rs")
            .arg("--inputs")
            .arg(point["inputs"].to_string()),
        0,
    );
    assert_eq!(value["base"]["sha256"], data["base"]["sha256"]);
    assert_eq!(value["candidate"]["sha256"], data["candidate"]["sha256"]);
    assert_eq!(value["evaluation"]["checks"]["FEE-01"]["assertion"], false);
    let fixed = json!({"amount":"10000","monthly_volume":"100000000","enterprise":"true"});
    let replay = result(
        cli("replay", "threshold.rs")
            .arg("--inputs")
            .arg(fixed.to_string()),
        0,
    );
    assert_eq!(replay["observed"], json!(["290", "250"]));
}

#[test]
fn unsupported_syntax_and_changed_spec_cannot_be_source_proofs() {
    let unsupported = result(
        cli("compare", "unsupported.rs").args(["--format", "json"]),
        2,
    );
    assert!(unsupported["compiler"].is_null());
    assert_eq!(unsupported["results"][0]["outcome"], "unsupported");
    let changed = result(
        cli("compare", "after.rs").args(["--baseline-spec", "weakened.json", "--format", "json"]),
        2,
    );
    assert_eq!(changed["target"], "spec_review");
}

#[cfg(unix)]
#[test]
fn a_missing_compiler_preserves_the_nested_model_report_but_blocks_the_source_verdict() {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir().unwrap();
    let solver = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|p| p.join("z3"))
        .find(|p| p.is_file())
        .unwrap();
    symlink(solver.canonicalize().unwrap(), tmp.path().join("z3")).unwrap();
    let data = result(
        cli("compare", "after.rs")
            .args(["--format", "json"])
            .env("PATH", tmp.path()),
        3,
    );
    assert_eq!(data["report"]["decision"], "pass");
    assert_eq!(data["decision"], "error");
    assert!(data["compiler"].is_null());
}
