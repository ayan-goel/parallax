use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

use serde_json::{json, Value};

fn diffstone(command: &str, model: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_diffstone"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fees"))
        .args([command, "--spec", "spec.json", "--model", model]);
    cmd
}

fn output(cmd: &mut Command, expected: i32) -> Output {
    let result = cmd.output().unwrap();
    assert_eq!(result.status.code(), Some(expected), "{result:?}");
    result
}

fn report(cmd: &mut Command, expected: i32) -> Value {
    let result = output(cmd.args(["--format", "json"]), expected);
    let data: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(data["exit_code"], expected);
    assert_eq!(data["target"], "model_only");
    assert_eq!(data["version"], 1);
    assert_eq!(data["results"].as_array().unwrap().len(), 5);
    data
}

#[test]
fn recorded_queries_reproduce_the_proof() {
    let data = report(&mut diffstone("verify", "correct.json"), 0);
    assert_eq!(data["decision"], "pass");
    let prefix = data["smt_prefix"].as_str().unwrap();
    for query in data["results"][0]["queries"].as_array().unwrap() {
        let mut z3 = Command::new("z3")
            .args(["-in", "-smt2"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let suffix = query["suffix"].as_str().unwrap();
        writeln!(z3.stdin.take().unwrap(), "{prefix}{suffix}").unwrap();
        let result = z3.wait_with_output().unwrap();
        assert!(result.status.success());
        assert_eq!(
            String::from_utf8(result.stdout).unwrap().trim(),
            query["status"]
        );
    }
}

#[test]
fn a_counterexample_round_trips_without_solver_access() {
    let data = report(&mut diffstone("verify", "threshold.json"), 1);
    let witness = &data["results"][0]["witness"];
    let result = output(
        diffstone("evaluate", "threshold.json")
            .env("PATH", "")
            .arg("--inputs")
            .arg(witness["inputs"].to_string()),
        0,
    );
    assert_eq!(
        &serde_json::from_slice::<Value>(&result.stdout).unwrap(),
        witness
    );

    let example = json!({"amount":"10000","enterprise":"true","monthly_volume":"100000000"});
    let result = output(
        diffstone("evaluate", "threshold.json")
            .arg("--inputs")
            .arg(example.to_string()),
        0,
    );
    let point: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(point["outputs"], json!({"old_fee":"290","new_fee":"250"}));
    assert_eq!(point["checks"]["FEE-01"]["assertion"], false);
}

#[test]
fn human_output_preserves_exit_codes_and_open_work() {
    for (model, args, path, code, expected) in [
        ("correct.json", &[][..], None, 0, "5/5"),
        ("threshold.json", &[], None, 1, "Replay  diffstone evaluate"),
        ("correct.json", &["--timeout-ms", "0"], None, 2, "Unknown"),
        ("correct.json", &[], Some(""), 3, "InfrastructureError"),
    ] {
        let mut cmd = diffstone("verify", model);
        if let Some(path) = path {
            cmd.env("PATH", path);
        }
        let result = output(cmd.args(args), code);
        let text = String::from_utf8(result.stdout).unwrap();
        assert!(text.contains(expected), "{text}");
        assert!(text.contains("model only"));
        assert!(text.contains("FEE-05"));
    }
}

#[test]
fn distinguish_timeouts_dependencies_and_unsupported_models() {
    let timeout = report(
        diffstone("verify", "correct.json").args(["--timeout-ms", "0"]),
        2,
    );
    assert_eq!(timeout["results"][1]["outcome"], "unknown");
    let missing = report(diffstone("verify", "correct.json").env("PATH", ""), 3);
    assert_eq!(missing["results"][2]["outcome"], "infrastructure_error");
    let invalid = report(&mut diffstone("verify", "unsupported.json"), 2);
    assert_eq!(invalid["results"][3]["outcome"], "unsupported");
    assert!(invalid["solver_version"].is_null());
    let unreadable = output(&mut diffstone("verify", "absent.json"), 3);
    assert!(unreadable.stdout.is_empty());
}

#[test]
fn reject_oversize_input_before_parsing_or_contacting_a_provider() {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(&vec![b'x'; 1024 * 1024 + 1]).unwrap();
    let result = output(&mut diffstone("verify", file.path().to_str().unwrap()), 3);
    assert!(String::from_utf8_lossy(&result.stderr).contains("exceeds"));
    let result = output(
        Command::new(env!("CARGO_BIN_EXE_diffstone"))
            .env("PATH", "")
            .arg("review")
            .arg(file.path()),
        3,
    );
    assert!(String::from_utf8_lossy(&result.stderr).contains("exceeds"));
}

#[cfg(unix)]
#[test]
fn a_plausible_but_false_violation_never_becomes_a_refutation() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let dir = tempfile::tempdir().unwrap();
    let z3 = dir.path().join("z3");
    // The same input is feasible for preservation, but cannot demonstrate
    // a violation. The solver response alone must carry no release authority.
    fs::write(
        &z3,
        r#"#!/bin/sh
if [ "$1" = "-version" ]; then
    echo 'Z3 version mock'
    exit 0
fi
while read -r line; do
    if [ "$line" = '(check-sat)' ]; then
        echo sat
        read -r request
        echo '((i0 10000) (i1 100000000) (i2 true))'
        exit 0
    fi
done
exit 1
"#,
    )
    .unwrap();
    fs::set_permissions(z3, fs::Permissions::from_mode(0o700)).unwrap();
    let data = report(
        diffstone("verify", "correct.json").env("PATH", dir.path()),
        2,
    );
    let preservation = &data["results"][0];
    assert_eq!(preservation["outcome"], "unknown");
    assert_eq!(preservation["reason"], "violation did not replay");
    assert!(preservation["witness"].is_null());
    assert_eq!(preservation["queries"][1]["assignment"][0], "10000");
    assert_eq!(data["results"][1]["reason"], "guard witness did not replay");
}
