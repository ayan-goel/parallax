//! A successful model or source audit cannot replace the original review gate.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

const BASELINE: [&str; 2] = ["--baseline-spec", "spec.json"];
const RECORD: [&str; 2] = ["--approval-record", "../agents/approval.json"];
const GOOD: [&str; 4] = ["--spec", "spec.json", "--model", "correct.json"];
const RUST: [&str; 6] = [
    "--spec",
    "spec.json",
    "--base",
    "before.rs",
    "--candidate",
    "threshold.rs",
];

fn cli(command: &str, inputs: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_parallax"));
    c.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fees"))
        .arg(command)
        .args(inputs)
        .args(["--format", "json"]);
    c
}

fn replay(file: &Path, inputs: &[&str]) -> Command {
    let mut cmd = cli("replay-evidence", inputs);
    cmd.arg("--report").arg(file);
    cmd
}

fn run(cmd: &mut Command, code: i32) -> Value {
    let out = cmd.output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(code),
        "{cmd:?} · {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{cmd:?} · {}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(data["exit_code"], code);
    data
}

fn audited(cmd: &mut Command, decision: &str) -> Value {
    let result = run(cmd, 0);
    assert_eq!(result["target"], "reviewed_evidence_replay");
    assert_eq!(result["version"], 1);
    assert_eq!(result["release_authority"], false);
    assert_eq!(result["saved_decision"], decision);
    let nested = &result["verification"];
    assert_eq!(nested["saved_decision"], decision);
    assert_eq!(nested["release_authority"], false);
    assert_eq!(nested["exit_code"], 0);
    result
}

#[test]
fn retained_baseline_preserves_both_verdicts_and_replays_cached_proofs() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("model.json");
    for (model, decision, code) in [("correct.json", "pass", 0), ("threshold.json", "fail", 1)] {
        let inputs = ["--spec", "spec.json", "--model", model];
        let mut verify = cli("verify", &inputs);
        verify
            .args(BASELINE)
            .arg("--cache-dir")
            .arg(dir.path().join("cache"));
        run(&mut verify, code);
        let report = run(&mut verify, code);
        assert_eq!(report["target"], "reviewed_model");
        assert!(report["verification"]["cache"]["reused"].as_u64().unwrap() > 0);
        fs::write(&file, report.to_string()).unwrap();
        let result = audited(replay(&file, &inputs).args(BASELINE), decision);
        assert_eq!(result["baseline_matches"], true);
        assert!(result["approval_matches"].is_null());
        assert_eq!(result["verification"]["target"], "evidence_replay");
        assert_eq!(result["verification"]["queries_replayed"], 10);
        run(&mut replay(&file, &inputs), 2);
    }
}

#[test]
fn trusted_record_and_optional_baseline_are_required_exactly_as_supplied() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("approved.json");
    let other = dir.path().join("other.json");
    fs::write(
        &other,
        concat!(include_str!("../../../examples/agents/approval.json"), " "),
    )
    .unwrap();
    for baseline in [false, true] {
        let mode = if baseline { &BASELINE[..] } else { &[] };
        let report = run(cli("verify", &GOOD).args(RECORD).args(mode), 0);
        assert_eq!(report["target"], "approved_model");
        fs::write(&file, report.to_string()).unwrap();
        let checked = audited(replay(&file, &GOOD).args(RECORD).args(mode), "pass");
        assert_eq!(checked["approval_matches"], true);
        assert_eq!(checked["baseline_matches"], json!(baseline.then_some(true)));
        run(replay(&file, &GOOD).args(mode), 2);
        let changed = run(
            replay(&file, &GOOD)
                .arg("--approval-record")
                .arg(&other)
                .args(mode),
            2,
        );
        assert_eq!(changed["approval_matches"], false);
        assert!(changed["verification"].is_null());
        let opposite = if baseline { &[][..] } else { &BASELINE[..] };
        run(replay(&file, &GOOD).args(RECORD).args(opposite), 2);
    }
}

#[test]
fn a_valid_nested_proof_cannot_mask_receipt_or_review_tampering() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("forged.json");
    let saved = run(cli("verify", &GOOD).args(BASELINE).args(RECORD), 0);
    let mut cmd = replay(&path, &GOOD);
    cmd.args(BASELINE).args(RECORD);
    for (pointer, replacement) in [
        ("/approval/reviewer", json!("other")),
        ("/approval/requirements", json!([])),
        ("/review/claims/0/approval_retained", json!(false)),
        ("/review/claims/0/checks", json!([{"status":"unsat"}])),
        ("/review/before_sha256", json!("0".repeat(64))),
        (
            "/verification/results/0/queries/0/suffix",
            json!("(check-sat)"),
        ),
        ("/exit_code", json!(1)),
    ] {
        let mut forged = saved.clone();
        let field = forged.pointer_mut(pointer).unwrap();
        assert_ne!(field, &replacement);
        *field = replacement;
        fs::write(&path, forged.to_string()).unwrap();
        run(&mut cmd, 2);
    }
    let duplicate =
        saved
            .to_string()
            .replacen(r#""approval":"#, r#""approval":null,"approval":"#, 1);
    assert_ne!(duplicate, saved.to_string());
    fs::write(&path, duplicate).unwrap();
    run(&mut cmd, 2);
}

#[test]
fn forged_retention_cannot_rescue_a_blocked_comparison() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("rejected.json");
    let inputs = ["--spec", "weakened.json", "--model", "threshold.json"];
    let mut blocked = run(cli("verify", &inputs).args(BASELINE), 2);
    assert!(blocked["verification"].is_null());
    fs::write(&file, blocked.to_string()).unwrap();
    let rejected = run(replay(&file, &inputs).args(BASELINE), 2);
    assert_eq!(rejected["baseline_matches"], false);
    assert!(rejected["verification"].is_null());
    // A real passing proof of the weaker policy does not authorize it.
    let standalone = run(&mut cli("verify", &inputs), 0);
    assert_eq!(standalone["decision"], "pass");
    fs::write(&file, standalone.to_string()).unwrap();
    run(replay(&file, &inputs).args(BASELINE), 2);
    blocked["verification"] = standalone;
    blocked["exit_code"] = json!(0);
    blocked["review"]["exit_code"] = json!(0);
    for claim in blocked["review"]["claims"].as_array_mut().unwrap() {
        claim["approval_retained"] = json!(true);
    }
    fs::write(&file, blocked.to_string()).unwrap();
    run(replay(&file, &inputs).args(BASELINE), 2);
}

#[test]
fn source_review_binds_baseline_bytes_and_compiled_observations() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("source.json");
    let baseline = dir.path().join("baseline.json");
    fs::write(
        &baseline,
        concat!(include_str!("../../../examples/fees/spec.json"), " "),
    )
    .unwrap();
    let mut saved = run(cli("compare", &RUST).args(BASELINE), 1);
    fs::write(&file, saved.to_string()).unwrap();
    let audit = audited(replay(&file, &RUST).args(BASELINE), "fail");
    assert_eq!(audit["baseline_matches"], true);
    assert_eq!(audit["verification"]["target"], "source_evidence_replay");
    assert_eq!(audit["verification"]["compiled_replays"], 6);
    assert_eq!(audit["verification"]["compiler_agreement"], "passed");
    run(&mut replay(&file, &RUST), 2);
    let changed = run(
        replay(&file, &RUST).arg("--baseline-spec").arg(&baseline),
        2,
    );
    assert_eq!(changed["baseline_matches"], false);
    assert!(changed["verification"].is_null());
    saved["review"]["claims"].as_array_mut().unwrap().pop();
    fs::write(&file, saved.to_string()).unwrap();
    run(replay(&file, &RUST).args(BASELINE), 2);
    saved.as_object_mut().unwrap().remove("review");
    fs::write(&file, saved.to_string()).unwrap();
    run(replay(&file, &RUST).args(BASELINE), 2);
}

#[test]
fn incompatible_review_options_fail_before_io_and_missing_inputs_are_file_errors() {
    let missing = Path::new("missing.json");
    let mixed = [
        "--spec",
        "spec.json",
        "--model",
        "correct.json",
        "--candidate",
        "threshold.rs",
    ];
    let graph = ["--graph", "missing"];
    let contract = [
        "--contract",
        "missing",
        "--callee",
        "missing",
        "--caller",
        "missing",
    ];
    // A pair of dependent options must not evade the record's target conflicts.
    let signature = [
        "--approval-signature",
        "missing",
        "--approval-policy",
        "missing",
    ];
    for (inputs, review) in [
        (&RUST[..], &RECORD[..]),
        (&RUST, &signature),
        (&mixed, &BASELINE),
        (&graph, &BASELINE),
        (&graph, &RECORD),
        (&graph, &signature),
        (&contract, &BASELINE),
        (&contract, &RECORD),
        (&contract, &signature),
    ] {
        let out = replay(missing, inputs).args(review).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{inputs:?} {review:?}");
        assert!(out.stdout.is_empty());
    }
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("report.json");
    let report = run(cli("verify", &GOOD).args(RECORD).args(BASELINE), 0);
    fs::write(&file, report.to_string()).unwrap();
    let no_solver = run(
        replay(&file, &GOOD)
            .args(RECORD)
            .args(BASELINE)
            .env("PATH", ""),
        3,
    );
    assert_eq!(no_solver["release_authority"], false);
    assert_eq!(no_solver["verification"]["exit_code"], 3);
    for (record, baseline) in [
        ("missing", "spec.json"),
        ("../agents/approval.json", "missing"),
    ] {
        let out = replay(&file, &GOOD)
            .args(["--approval-record", record, "--baseline-spec", baseline])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(3));
    }
}
