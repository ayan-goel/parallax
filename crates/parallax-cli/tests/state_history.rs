//! An invariant revision cannot explain away a failure of the preceding model.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

const SYSTEM: &str = include_str!("../../../examples/refunds/system.json");
const SPEC: &str = include_str!("../../../examples/refunds/spec.json");

fn cli(dir: &Path, name: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(dir).arg(name);
    cmd
}

fn run(cmd: &mut Command, code: i32) -> Value {
    let output = cmd.output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(code),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(value["exit_code"], code);
    value
}

fn setup() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    fs::write(d.join("spec"), SPEC).unwrap();
    fs::write(d.join("system"), SYSTEM).unwrap();
    for name in ["correct", "double"] {
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../../examples/refunds/{name}.json")),
            d.join(name),
        )
        .unwrap();
    }
    tmp
}

fn archive(d: &Path, label: &str, model: &str, state: bool, exit: i32) -> Value {
    let mut verify = cli(d, if state { "induct" } else { "verify" });
    let mut archive = cli(d, "history");
    archive.args([
        "archive",
        "--dir",
        "store",
        "--revision",
        label,
        "--report",
        "proof",
    ]);
    for cmd in [&mut verify, &mut archive] {
        cmd.args(["--spec", "spec", "--model", model]);
        if state {
            cmd.args(["--system", "system"]);
        }
    }
    let proof = run(verify.args(["--format", "json"]), exit);
    fs::write(d.join("proof"), proof.to_string()).unwrap();
    let result = run(&mut archive, 0);
    assert_eq!(result["published"], true);
    assert_eq!(result["release_authority"], false);
    if state {
        assert_eq!(result["target"], "state_archive");
        assert_eq!(result["audit"]["model_audit"]["queries_replayed"], 18);
    }
    proof
}

fn replay(d: &Path, labels: &[&str]) -> Command {
    let mut cmd = cli(d, "history");
    cmd.args(["replay", "--dir", "store"]);
    for label in labels {
        cmd.args(["--revision", label]);
    }
    cmd
}

#[test]
fn detects_regression_and_fix_only_on_comparable_complete_state_snapshots() {
    let tmp = setup();
    let d = tmp.path();
    archive(d, "plain", "correct", false, 0);
    let good = archive(d, "good", "correct", true, 0);
    archive(d, "bug", "double", true, 1);
    archive(d, "fixed", "correct", true, 0);
    fs::write(d.join("system"), format!("{SYSTEM} ")).unwrap();
    archive(d, "different", "double", true, 1);
    fs::write(d.join("spec"), format!("{SPEC} ")).unwrap();
    archive(d, "reformatted", "correct", true, 0);
    fs::write(d.join("system"), "invalid").unwrap();
    fs::write(d.join("proof"), "invalid").unwrap();
    let skipped = run(replay(d, &["bug"]).env("PATH", ""), 2);
    assert_eq!(skipped["target"], "model_history");
    assert_eq!(skipped["entries"][0]["change"], "gap");
    assert!(skipped["entries"][0]["diagnostic"]
        .as_str()
        .unwrap()
        .contains("--include-state"));
    let timeline = run(
        replay(
            d,
            &["plain", "good", "bug", "fixed", "different", "reformatted"],
        )
        .arg("--include-state"),
        0,
    );
    assert_eq!(timeline["target"], "evidence_history");
    assert_eq!(
        timeline["first_failure"],
        json!({"revision":"bug","ids":["REF-05"]})
    );
    let entries = &timeline["entries"];
    assert_eq!(entries[1]["change"], "target_changed");
    assert_eq!(entries[1]["system_sha256"], good["system_sha256"]);
    assert_eq!(entries[1]["spec_sha256"], good["original_spec_sha256"]);
    assert_eq!(
        entries[1]["expanded_spec_sha256"],
        good["report"]["spec_sha256"]
    );
    assert_eq!(entries[1]["claims"][8]["id"], "IND-STEP");
    assert_eq!(entries[2]["change"], "regression");
    assert_eq!(entries[3]["change"], "fix");
    assert_eq!(entries[3]["resolved"], json!(["REF-05"]));
    assert_eq!(entries[4]["change"], "system_changed");
    assert_eq!(entries[5]["change"], "requirements_changed");
    for i in [1, 4, 5] {
        assert!(entries[i].get("resolved").is_none());
    }
}

fn checksum(saved: &Value) -> String {
    let mut digest = Sha256::new().chain_update(b"parallax-history-v3");
    for key in ["revision", "spec", "model", "system", "report"] {
        let raw = saved[key].as_str().unwrap();
        digest.update((raw.len() as u64).to_be_bytes());
        digest.update(raw);
    }
    format!("{:x}", digest.finalize())
}

#[test]
fn regenerated_checks_reject_substituted_systems_even_with_a_new_snapshot_checksum() {
    let tmp = setup();
    let d = tmp.path();
    archive(d, "first", "double", true, 1);
    archive(d, "later", "correct", true, 0);
    let path = d.join("store/revision-first.json");
    let original: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(original["version"], 3);
    assert_eq!(original["sha256"], checksum(&original));
    let mut duplicate = cli(d, "history");
    duplicate.args([
        "archive",
        "--dir",
        "store",
        "--revision",
        "first",
        "--report",
        "proof",
        "--spec",
        "spec",
        "--model",
        "correct",
        "--system",
        "system",
    ]);
    assert_eq!(run(&mut duplicate, 2)["published"], false);
    assert_eq!(
        original,
        serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap()
    );
    let mismatch = run(
        replay(d, &["later"]).args(["--include-state", "--timeout-ms", "777"]),
        2,
    );
    assert_eq!(mismatch["entries"][0]["change"], "gap");
    let mut modified = original.clone();
    modified["system"] = json!(format!("{SYSTEM} "));
    fs::write(&path, modified.to_string()).unwrap();
    let gap = run(
        replay(d, &["first"]).arg("--include-state").env("PATH", ""),
        2,
    );
    assert!(gap["entries"][0].get("audit").is_none());
    modified["sha256"] = json!(checksum(&modified));
    fs::write(&path, modified.to_string()).unwrap();
    let replayed = run(replay(d, &["first", "later"]).arg("--include-state"), 2);
    assert_eq!(replayed["entries"][0]["audit"]["inputs_match"], false);
    assert_eq!(replayed["entries"][1]["change"], "after_gap");
    assert!(replayed["first_failure"].is_null());
}

#[test]
fn reject_wrong_targets_before_io_and_prevent_unaudited_publication() {
    let tmp = setup();
    let d = tmp.path();
    for args in [
        &["--base", "a", "--candidate", "b"][..],
        &["--model", "x", "--candidate", "b"],
        &[],
    ] {
        let out = cli(d, "history")
            .args([
                "archive",
                "--dir",
                "store",
                "--revision",
                "bad",
                "--spec",
                "missing",
                "--system",
                "missing",
                "--report",
                "missing",
            ])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
    }
    archive(d, "model", "correct", false, 0);
    let result = run(
        cli(d, "history").args([
            "archive",
            "--dir",
            "store",
            "--revision",
            "bad",
            "--spec",
            "spec",
            "--model",
            "correct",
            "--system",
            "system",
            "--report",
            "proof",
        ]),
        2,
    );
    assert_eq!(result["published"], false);
    assert!(!d.join("store/revision-bad.json").exists());
}
