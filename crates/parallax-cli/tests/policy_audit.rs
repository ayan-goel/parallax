//! A witness is about the relation between two specifications. Recheck the
//! exact pair and its symbolic inputs without trusting recorded solver text.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn command(proposal: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fees"))
        .args([
            "review-spec",
            "--baseline-spec",
            "spec.json",
            "--spec",
            proposal,
            "--format",
            "json",
        ]);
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
    let result: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(result["exit_code"], code);
    result
}

fn audit(doc: &Value, proposal: &str, code: i32) -> Value {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("review");
    fs::write(&path, doc.to_string()).unwrap();
    let result = run(command(proposal).arg("--audit").arg(path), code);
    assert_eq!(result["target"], "spec_review_replay");
    assert_eq!(result["version"], 1);
    assert_eq!(result["release_authority"], false);
    result
}

#[test]
fn audit_retains_a_policy_rejection_and_accepts_an_alternative_valid_assignment() {
    let mut doc = run(&mut command("weakened.json"), 2);
    let result = audit(&doc, "weakened.json", 0);
    assert_eq!(result["saved_exit_code"], 2);
    assert_eq!(result["queries_replayed"], 3);
    assert_eq!(result["witnesses_checked"], 1);
    let loss = &mut doc["claims"][0]["checks"][1];
    let amount = if loss["assignment"][0] == "10000" {
        "20000"
    } else {
        "10000"
    };
    loss["assignment"][0] = json!(amount);
    loss["witness"]["inputs"]["amount"] = json!(amount);
    audit(&doc, "weakened.json", 0);
    audit(&doc, "spec.json", 2);
}

#[test]
fn reject_forged_policy_checks_before_solver_access() {
    let saved = run(&mut command("weakened.json"), 2);
    for (key, value) in [
        ("/exit_code", json!(0)),
        ("/before_sha256", json!("other")),
        ("/target", json!("other")),
        ("/assignment_order/0", json!("other")),
        ("/claims/0/approval_retained", json!(true)),
        (
            "/claims/0/checks/1/witness/inputs/monthly_volume",
            json!("100000001"),
        ),
        ("/claims/0/checks/1/assignment/1", json!("100000001")),
        ("/claims/0/checks/1/suffix", json!("(check-sat)")),
        ("/smt_prefix", json!("(exit)")),
        ("/claims/0/checks/1/purpose", json!("weaker_assertion")),
        ("/claims/0/checks/1/elapsed_ms", json!(-1)),
        ("/claims/0/checks", json!([])),
    ] {
        let mut bad = saved.clone();
        let field = bad.pointer_mut(key).unwrap();
        assert_ne!(field, &value);
        *field = value;
        let rejected = audit(&bad, "weakened.json", 2);
        assert_eq!(rejected["queries_replayed"], 0, "{key}");
    }
    let mut false_absence = saved;
    let loss = &mut false_absence["claims"][0]["checks"][1];
    loss["status"] = json!("unsat");
    loss["witness"] = Value::Null;
    loss["assignment"] = Value::Null;
    let mismatch = audit(&false_absence, "weakened.json", 3);
    assert_eq!(mismatch["solver_agreement"], "failed");
}

#[test]
fn unchanged_manifests_need_no_solver_and_inconclusive_results_cannot_pass() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("saved");
    let doc = run(command("spec.json").env("PATH", ""), 0);
    fs::write(&path, doc.to_string()).unwrap();
    let checked = run(
        command("spec.json")
            .env("PATH", "")
            .arg("--audit")
            .arg(&path),
        0,
    );
    assert_eq!(checked["queries_replayed"], 0);
    assert_eq!(checked["saved_exit_code"], 0);
    let incomplete = run(command("weakened.json").args(["--timeout-ms", "0"]), 2);
    fs::write(&path, incomplete.to_string()).unwrap();
    let refused = run(
        command("weakened.json")
            .args(["--timeout-ms", "0", "--audit"])
            .arg(&path),
        2,
    );
    assert_eq!(refused["queries_replayed"], 0);
    let changed = run(&mut command("weakened.json"), 2);
    fs::write(&path, changed.to_string()).unwrap();
    run(
        command("weakened.json")
            .arg("--audit")
            .arg(&path)
            .env("PATH", ""),
        3,
    );
    fs::write(
        &path,
        changed.to_string().replacen('{', "{\"version\":1,", 1),
    )
    .unwrap();
    run(
        command("weakened.json")
            .arg("--audit")
            .arg(&path)
            .env("PATH", ""),
        2,
    );
}

#[test]
fn reject_a_missing_guard_witness_and_a_tampered_weaker_assertion() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("policy");
    let file = path.to_str().unwrap();
    let mut proposal: Value =
        serde_json::from_slice(include_bytes!("../../../examples/fees/spec.json")).unwrap();
    proposal["requirements"][4]["assert"] = json!({"defined":{"ref":"new_fee"}});
    fs::write(&path, proposal.to_string()).unwrap();
    let mut saved = run(&mut command(file), 2);
    let checked = audit(&saved, file, 0);
    assert_eq!(checked["witnesses_checked"], 1);
    assert_eq!(
        saved["claims"][4]["checks"][2]["witness"]["outputs"]["old_fee"],
        Value::Null
    );
    saved["claims"][4]["checks"][2]["witness"]["outputs"]["old_fee"] = json!("0");
    assert_eq!(audit(&saved, file, 2)["queries_replayed"], 0);

    proposal["requirements"][4]["when"] = json!({"eq":[{"div":[{"ref":"amount"},0]},{"u64":0}]});
    fs::write(&path, proposal.to_string()).unwrap();
    let mut invalid = run(&mut command(file), 2);
    let check = &mut invalid["claims"][4]["checks"][0];
    assert_eq!(check["status"], "unresolved");
    assert!(check["witness"].is_object());
    assert_eq!(audit(&invalid, file, 2)["queries_replayed"], 0);
    // Turn an independently observable undefined guard into a false claim of
    // absence. The fresh witness contradicts that answer even though the
    // review itself cannot decide coverage on an undefined domain.
    let check = &mut invalid["claims"][4]["checks"][0];
    check["status"] = json!("unsat");
    for field in ["reason", "assignment", "witness"] {
        check[field] = Value::Null;
    }
    let contradicted = audit(&invalid, file, 3);
    assert_eq!(contradicted["solver_agreement"], "failed");
}
