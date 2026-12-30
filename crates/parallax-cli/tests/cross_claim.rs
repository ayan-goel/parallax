//! A solver double deliberately hides an error at one input while exposing it
//! in a different claim's sample. No real solver inconsistency is required.
#![cfg(unix)]
#[path = "cross_claim/repair_samples.rs"]
mod repair_samples;
#[path = "cross_claim/rust_samples.rs"]
mod rust_samples;
use serde_json::{json, Value};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fs::write(
        d.join("model"),
        json!({"version":1,"bindings":[{"name":"out","value":{"ref":"flag"}}]}).to_string(),
    )
    .unwrap();
    let solver = d.join("z3");
    fs::write(
        &solver,
        r#"#!/bin/sh
if [ "$1" = "-version" ]; then echo 'Z3 version consistency-test';exit 0;fi
status=sat
while read -r line; do
  case "$line" in
    "(assert (or (not ok"*) status=unsat ;;
    "(check-sat)")
       read -r values < assignments
       if [ "$status" = unsat ]; then
          case "$values" in
            violation*) values="${values#violation }" ;;
            *) echo unsat;exit 0 ;;
          esac
       fi
       printf '%s\n' "${values#* }" > assignments
       echo sat
       read -r request
       echo "((i0 ${values%% *}))"
       exit 0 ;;
  esac
done
exit 1
"#,
    )
    .unwrap();
    fs::set_permissions(solver, fs::Permissions::from_mode(0o700)).unwrap();
    dir
}

fn spec(d: &Path, claims: &[&str]) {
    let claims: Vec<Value> = claims
        .iter()
        .map(|&id| {
            let (guard, assertion) = match id {
                "A" | "D" => (json!({"bool":true}), json!({"not":{"ref":"out"}})),
                "B" => (json!({"ref":"flag"}), json!({"ref":"out"})),
                "C" => (json!({"not":{"ref":"flag"}}), json!({"not":{"ref":"out"}})),
                "U" => (
                    json!({"if":[{"ref":"flag"},
                 {"eq":[{"div":[{"u64":1},0]},{"u64":0}]},{"bool":true}]}),
                    json!({"bool":true}),
                ),
                _ => unreachable!(),
            };
            json!({
                "id":id, "revision":1, "required":true, "approved":true,
                "description":"Controlled probe", "when":guard, "assert":assertion
            })
        })
        .collect();
    fs::write(
        d.join("spec"),
        json!({"version":1,"scope":"Synthetic solver consistency",
        "inputs":[{"name":"flag","type":"bool"}],"outputs":[{"name":"out","type":"bool"}],
        "requirements":claims})
        .to_string(),
    )
    .unwrap();
}

fn run(d: &Path, assignments: &str, args: &[&str], code: i32) -> Value {
    fs::write(d.join("assignments"), format!("{assignments} \n")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_parallax"))
        .current_dir(d)
        .env("PATH", d)
        .args(args)
        .args(["--spec", "spec", "--model", "model", "--format", "json"])
        .output()
        .unwrap();
    let doc: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(code), "{doc}");
    assert_eq!(doc["exit_code"], code);
    doc
}

#[test]
fn a_feasible_sample_challenges_other_proofs_in_either_manifest_order() {
    let dir = fixture();
    let d = dir.path();
    for (order, points, index) in [(["A", "B"], "false true", 0), (["B", "A"], "true false", 1)] {
        spec(d, &order);
        let report = run(d, points, &["verify"], 3);
        let bad = &report["results"][index];
        assert_eq!(bad["outcome"], "infrastructure_error");
        assert_eq!(bad["witness"]["inputs"]["flag"], "true");
        assert_eq!(bad["queries"][1]["status"], "unsat");
        assert!(bad["reason"].as_str().unwrap().contains('B'));
        assert_eq!(report["results"][1 - index]["outcome"], "proven");
    }
    spec(d, &["C", "B"]);
    run(d, "false true", &["verify"], 0);
}

#[test]
fn quarantine_only_the_contradicted_key_even_on_a_warm_hit() {
    let tmp = fixture();
    let d = tmp.path();
    let cached = ["verify", "--cache-dir", "store"];
    spec(d, &["A"]);
    let seed = run(d, "false", &cached, 0);
    spec(d, &["A", "B"]);
    let failed = run(d, "true", &cached, 3);
    let record = &failed["results"][0]["cache"];
    assert_eq!(record["reused"], true);
    assert_eq!(record["solver_calls"], 0);
    assert_eq!(failed["cache"]["solver_calls"], 2);
    let path = d.join(format!(
        "store/{}.quarantine",
        record["key"].as_str().unwrap()
    ));
    let note: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(note["prior_spec_sha256"], seed["spec_sha256"]);
    assert_eq!(note["spec_sha256"], failed["spec_sha256"]);
    assert_eq!(note["requirement"], "A");
    assert_eq!(note["sample_requirement"], "B");
    assert_eq!(note["sample_purpose"], "feasibility");
    let second = run(d, "", &cached, 3);
    assert_eq!(second["cache"]["solver_calls"], 0);
    assert_eq!(second["results"][1]["outcome"], "proven");
}

#[test]
fn saved_evidence_cannot_claim_a_proof_contradicted_by_another_guard_sample() {
    let dir = fixture();
    let d = dir.path();
    // B's guard is always true here. The recorded and new assignments are
    // interchangeable for B alone, but true disproves the claimed proof of A.
    spec(d, &["A", "B"]);
    let mut data: Value = serde_json::from_slice(&fs::read(d.join("spec")).unwrap()).unwrap();
    data["requirements"][1]["when"] = json!({"bool":true});
    data["requirements"][1]["assert"] = json!({"eq":[{"ref":"out"},{"ref":"flag"}]});
    fs::write(d.join("spec"), data.to_string()).unwrap();
    let mut doc = run(d, "false false", &["verify"], 0);
    let replay = ["replay-evidence", "--report", "report"];
    fs::write(d.join("report"), doc.to_string()).unwrap();
    let fresh = run(d, "false true", &replay, 3);
    assert_eq!(fresh["solver_agreement"], "failed");
    doc["results"][1]["queries"][0]["assignment"] = json!(["true"]);
    fs::write(d.join("report"), doc.to_string()).unwrap();
    let invalid = run(d, "false false", &replay, 2);
    assert_eq!(invalid["queries_replayed"], 0);
    assert_eq!(invalid["witnesses"], "failed");
}

#[test]
fn a_warm_sample_can_challenge_a_new_proof_with_an_undefined_guard() {
    let tmp = fixture();
    let d = tmp.path();
    let cached = ["verify", "--cache-dir", "store"];
    spec(d, &["B"]);
    run(d, "true", &cached, 0);
    spec(d, &["U", "B"]);
    let failed = run(d, "false", &cached, 3);
    assert_eq!(failed["results"][1]["cache"]["reused"], true);
    let bad = &failed["results"][0];
    assert_eq!(bad["outcome"], "infrastructure_error");
    assert_eq!(bad["witness"]["checks"]["U"]["when"], Value::Null);
    assert_eq!(failed["cache"]["solver_calls"], 2);
}

#[test]
fn a_refutation_can_disprove_a_different_id_without_losing_the_original_failure() {
    let tmp = fixture();
    let d = tmp.path();
    spec(d, &["A", "D"]);
    let report = run(
        d,
        "false false violation true",
        &["verify", "--cache-dir", "store", "--fresh"],
        3,
    );
    assert_eq!(report["results"][0]["outcome"], "infrastructure_error");
    assert_eq!(report["results"][1]["outcome"], "refuted");
    assert_eq!(
        report["results"][0]["witness"],
        report["results"][1]["witness"]
    );
    assert!(report["results"][0]["reason"]
        .as_str()
        .unwrap()
        .contains("D violation"));
}

#[test]
fn original_violation_also_challenges_other_claims_about_the_replacement() {
    let tmp = fixture();
    let d = tmp.path();
    // The replacement satisfies B's old failure at true but breaks A there.
    // Its two new solver samples use false and cannot expose the hidden fault.
    spec(d, &["B", "A"]);
    let mut data: Value = serde_json::from_slice(&fs::read(d.join("spec")).unwrap()).unwrap();
    data["requirements"][0]["when"] = json!({"bool":true});
    data["requirements"][0]["assert"] = json!({"eq":[{"ref":"flag"},{"ref":"out"}]});
    fs::write(d.join("spec"), data.to_string()).unwrap();
    fs::write(
        d.join("old"),
        json!({"version":1,"bindings":[{"name":"out","value":{"bool":false}}]}).to_string(),
    )
    .unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_parallax"));
    command.current_dir(d).env("PATH", d).args([
        "check-repair",
        "--spec",
        "spec",
        "--model",
        "old",
        "--replacement",
        "model",
    ]);
    for audit in [false, true] {
        fs::write(
            d.join("assignments"),
            "false violation true false false false\n",
        )
        .unwrap();
        if audit {
            command.args(["--audit", "saved"]);
        }
        let output = command.output().unwrap();
        let doc: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(output.status.code(), Some(3));
        assert_eq!(doc["exit_code"], 3);
        if audit {
            assert_eq!(doc["original"]["exit_code"], 0);
            assert_eq!(doc["follow_up"]["exit_code"], 0);
        } else {
            assert_eq!(doc["diagnoses"][0]["repaired"], true);
            assert_eq!(doc["replacement"]["decision"], "pass");
            assert!(doc["diagnostic"].as_str().unwrap().contains("for A"));
            fs::write(d.join("saved"), doc.to_string()).unwrap();
        }
    }
}

fn split_run(d: &Path, points: &str, audit: bool, expected: i32) -> Value {
    let mut command = Command::new(env!("CARGO_BIN_EXE_parallax"));
    command.current_dir(d).env("PATH", d).args([
        "check-split",
        "--spec",
        "spec",
        "--model",
        "model",
        "--plan",
        "plan",
    ]);
    fs::write(d.join("assignments"), format!("{points} \n")).unwrap();
    if audit {
        command.args(["--audit", "saved"]);
    }
    let out = command.output().unwrap();
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        out.status.code(),
        Some(expected),
        "audit={audit}, {:?}",
        result["diagnostic"]
    );
    assert_eq!(result["exit_code"], expected);
    if !audit {
        fs::write(d.join("saved"), result.to_string()).unwrap();
    }
    result
}

fn split_fixture(cases: Value, extra: bool) -> tempfile::TempDir {
    let dir = fixture();
    let d = dir.path();
    spec(d, if extra { &["C", "A"] } else { &["C"] });
    let mut data: Value = serde_json::from_slice(&fs::read(d.join("spec")).unwrap()).unwrap();
    data["requirements"][0]["when"] = json!({"bool":true});
    data["requirements"][0]["assert"] = json!({"bool":true});
    fs::write(d.join("spec"), data.to_string()).unwrap();
    fs::write(
        d.join("plan"),
        json!({"version":1,"id":"C","cases":cases}).to_string(),
    )
    .unwrap();
    dir
}

#[test]
fn a_case_sample_can_contradict_an_unrelated_original_proof() {
    let dir = split_fixture(json!([{"ref":"flag"},{"not":{"ref":"flag"}}]), true);
    // Only the first generated case sees true, which refutes original A.
    let points = "false false false true false";
    let result = split_run(dir.path(), points, false, 3);
    assert_eq!(result["original"]["decision"], "pass");
    assert!(result["diagnostic"]
        .as_str()
        .unwrap()
        .contains("original A"));
    let checked = split_run(dir.path(), points, true, 3);
    assert_eq!(checked["original"]["exit_code"], 0);
    assert_eq!(checked["follow_up"]["exit_code"], 0);
}

#[test]
fn original_sample_exposes_a_coverage_gap_even_if_both_cases_pass() {
    let dir = split_fixture(
        json!([{"not":{"ref":"flag"}},{"not":{"ref":"flag"}}]),
        false,
    );
    // Both cases are feasible. Only the original sample is uncovered.
    let result = split_run(dir.path(), "true false false false", false, 3);
    assert!(result["diagnostic"]
        .as_str()
        .unwrap()
        .contains("SPLIT-COVERAGE"));
    split_run(dir.path(), "false false false false", true, 3);
}

#[test]
fn a_new_replay_assignment_cannot_be_ignored_across_stages() {
    let dir = split_fixture(
        json!([{"not":{"ref":"flag"}},{"not":{"ref":"flag"}}]),
        false,
    );
    // No saved sample shows the issue. Only a new answer to the original
    // feasibility query challenges the solver's false claim of coverage.
    split_run(dir.path(), "false false false false", false, 0);
    split_run(dir.path(), "true false false false", true, 3);
}
