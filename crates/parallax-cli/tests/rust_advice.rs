//! A source advisor selects an operator. Only a fresh comparison can check it.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const BAD: &str = include_str!("../../../examples/fees/threshold.rs");

fn command(candidate: impl AsRef<Path>, id: &str) -> Command {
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
        .arg(candidate.as_ref())
        .args(["--id", id]);
    cmd
}

fn answer(operator: &str) -> Value {
    json!({"version":1,"explanation":"Check the equality boundary.",
           "threshold_index":0,"operator":operator})
}

fn report(cmd: &mut Command, code: i32) -> Value {
    let output = cmd.output().unwrap();
    assert_eq!(output.status.code(), Some(code), "{cmd:?} · {output:?}");
    let data: Value =
        serde_json::from_slice(&output.stdout).unwrap_or_else(|_| panic!("{cmd:?} · {output:?}"));
    assert_eq!(data["version"], 1);
    assert_eq!(data["exit_code"], code);
    assert_eq!(data["release_authority"], false);
    data
}

fn check_original(data: &Value) {
    assert_eq!(data["target"], "rust_advice");
    assert_eq!(data["id"], "FEE-01");
    let pair = &data["original"];
    assert_eq!(pair["decision"], "fail");
    assert_eq!(pair["results"][0]["id"], "FEE-01");
    assert_eq!(pair["results"][0]["outcome"], "refuted");
    let failure = pair["replays"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["purpose"] == "violation" && r["id"] == "FEE-01")
        .unwrap();
    assert_eq!(failure["inputs"]["monthly_volume"], "100000000");
    assert_eq!(failure["observed"], failure["expected"]);
    assert_ne!(failure["observed"][0], failure["observed"][1]);
}

#[test]
fn recorded_repair_rechecks_the_complete_pair_without_touching_the_candidate() {
    let dir = tempfile::tempdir().unwrap();
    let candidate = dir.path().join("threshold.rs");
    let path = dir.path().join("suggestion.json");
    fs::write(&candidate, BAD).unwrap();
    fs::write(&path, answer(">").to_string()).unwrap();
    let data = report(command(&candidate, "FEE-01").arg("--recorded").arg(path), 0);
    check_original(&data);
    assert_eq!(data["provider"], "recorded");
    assert_eq!(data["advice"], answer(">"));
    let start = BAD.find(">=").unwrap();
    assert_eq!(
        data["edit"],
        json!({
            "previous": ">=", "operator": ">", "byte_start": start, "byte_end": start+2
        })
    );
    let checked = &data["replacement"];
    assert_eq!(checked["decision"], "pass");
    assert_eq!(checked["base"], data["original"]["base"]);
    assert_eq!(checked["spec_sha256"], data["original"]["spec_sha256"]);
    let expected = BAD.replace(" >= ", " > ");
    assert_eq!(
        checked["candidate"]["sha256"],
        format!("{:x}", Sha256::digest(expected))
    );
    assert_eq!(checked["results"].as_array().unwrap().len(), 5);
    assert!(checked["results"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["outcome"] == "proven"));
    assert_eq!(checked["replays"].as_array().unwrap().len(), 5);
    assert_eq!(data["witnesses"][0]["id"], "FEE-01");
    assert_eq!(data["witnesses"][0]["resolved"], true);
    assert_eq!(fs::read_to_string(candidate).unwrap(), BAD);
}

#[test]
fn missing_approval_keeps_replacement_incomplete_but_replays_the_original_violation() {
    let dir = tempfile::tempdir().unwrap();
    let mut spec: Value =
        serde_json::from_str(include_str!("../../../examples/fees/spec.json")).unwrap();
    spec["requirements"][1]["approved"] = json!(false);
    fs::write(dir.path().join("spec.json"), spec.to_string()).unwrap();
    fs::write(
        dir.path().join("before.rs"),
        include_bytes!("../../../examples/fees/before.rs"),
    )
    .unwrap();
    fs::write(dir.path().join("threshold.rs"), BAD).unwrap();
    fs::write(dir.path().join("reply.json"), answer(">").to_string()).unwrap();
    let data = report(
        command("threshold.rs", "FEE-01")
            .current_dir(dir.path())
            .args(["--recorded", "reply.json"]),
        2,
    );
    check_original(&data);
    let checked = &data["replacement"];
    assert_eq!(checked["decision"], "incomplete");
    assert_eq!(checked["results"][1]["id"], "FEE-02");
    assert_eq!(checked["results"][1]["approved"], false);
    assert!(checked["results"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["outcome"] == "proven"));
    let original = data["original"]["replays"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["purpose"] == "violation")
        .unwrap();
    let replay = &data["witnesses"][0];
    assert_eq!(replay["id"], "FEE-01");
    assert_eq!(replay["inputs"], original["inputs"]);
    assert_eq!(replay["original"], original["observed"]);
    assert_eq!(replay["resolved"], true);
    assert_eq!(replay["replacement"][0], replay["original"][0]);
    assert_eq!(replay["replacement"][1], replay["original"][0]);
}

#[test]
fn resolving_the_old_witness_cannot_hide_new_required_violations() {
    // '<' fixes equality but exchanges the rates above and below the threshold.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("suggestion.json");
    fs::write(&path, answer("<").to_string()).unwrap();
    let data = report(
        command("threshold.rs", "FEE-01")
            .arg("--recorded")
            .arg(path),
        1,
    );
    check_original(&data);
    assert_eq!(data["witnesses"][0]["resolved"], true);
    assert_eq!(data["replacement"]["decision"], "fail");
    let failed: Vec<_> = data["replacement"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["outcome"] == "refuted")
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(failed, ["FEE-01", "FEE-02"]);
}

#[test]
fn reject_arbitrary_source_bad_sites_and_unchanged_operators() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("reply.json");
    let mut extra = answer(">");
    extra["source"] = json!("pub fn forged() -> u64 { 0 }");
    let mut unknown = answer(">");
    unknown["threshold_index"] = json!(1);
    for invalid in [
        extra,
        unknown,
        answer(">="),
        answer("> 0 { panic!() } else if amount <"),
        json!([1, "positional reply", 0, ">"]),
    ] {
        fs::write(&path, invalid.to_string()).unwrap();
        let data = report(
            command("threshold.rs", "FEE-01")
                .arg("--recorded")
                .arg(&path),
            2,
        );
        check_original(&data);
        assert!(data["replacement"].is_null());
        assert!(data["diagnostic"].is_string());
    }
}

#[test]
fn require_exactly_one_provider_before_io() {
    for args in [
        &[][..],
        &["--recorded", "missing", "--codex"],
        &["--session", "missing", "--codex"],
        &["--session", "missing", "--recorded", "missing"],
    ] {
        let output = command("missing.rs", "FEE-01")
            .env("PATH", "")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn a_passing_target_or_missing_solver_cannot_trigger_a_request() {
    let dir = tempfile::tempdir().unwrap();
    for (candidate, id) in [("after.rs", "FEE-01"), ("threshold.rs", "FEE-02")] {
        let data = report(command(candidate, id).arg("--session").arg(dir.path()), 2);
        assert_eq!(data["target"], "rust_advice");
        assert!(data["replacement"].is_null());
        assert!(data.get("prompt").is_none());
    }
    let unavailable = report(
        command("threshold.rs", "FEE-01")
            .arg("--session")
            .arg(dir.path())
            .env("PATH", ""),
        3,
    );
    assert_eq!(unavailable["original"]["exit_code"], 3);
    assert!(unavailable.get("prompt").is_none());
}

fn request(cmd: &mut Command, dir: &Path) -> PathBuf {
    let task = report(cmd, 2);
    assert_eq!(task["target"], "agent_request");
    assert_eq!(task["status"], "awaiting_response");
    assert_eq!(task["role"], "rust_advisor");
    assert!(task["prompt"].as_str().unwrap().contains("FEE-01"));
    let name = task["response_file"].as_str().unwrap();
    let digest = name
        .strip_prefix("rust_advisor-")
        .unwrap()
        .strip_suffix(".json")
        .unwrap();
    assert_eq!(digest.len(), 64);
    assert!(digest.bytes().all(|b| b.is_ascii_hexdigit()));
    dir.join(name)
}

#[test]
fn session_rechecks_the_original_and_binds_exact_source_and_timeout() {
    let dir = tempfile::tempdir().unwrap();
    let files = [
        (
            "spec.json",
            include_str!("../../../examples/fees/spec.json"),
        ),
        (
            "before.rs",
            include_str!("../../../examples/fees/before.rs"),
        ),
        ("threshold.rs", BAD),
    ];
    for (name, contents) in files {
        fs::write(dir.path().join(name), contents).unwrap();
    }
    let mut cmd = command("threshold.rs", "FEE-01");
    cmd.current_dir(dir.path()).arg("--session").arg(dir.path());
    let response = request(&mut cmd, dir.path());
    fs::write(&response, answer(">").to_string()).unwrap();
    let data = report(&mut cmd, 0);
    check_original(&data);
    assert_eq!(data["provider"], "session");
    assert_eq!(data["replacement"]["decision"], "pass");
    // Byte changes must invalidate the response even if the witness stays the same.
    for (name, contents) in files {
        let path = dir.path().join(name);
        fs::write(&path, format!("{contents}\n")).unwrap();
        assert_ne!(request(&mut cmd, dir.path()), response, "{name}");
        fs::write(&path, contents).unwrap();
    }
    cmd.args(["--timeout-ms", "5001"]);
    assert_ne!(request(&mut cmd, dir.path()), response);
}

#[test]
fn edit_second_comparison_after_utf8_comments_and_crlf_without_touching_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let candidate = dir.path().join("branches.rs");
    let reply = dir.path().join("reply.json");
    let correct = include_str!("../../../examples/fees/branches.rs")
        .replace(
            "if amount >= 40",
            "// Boundary 40¢ uses > or >=?\n        if amount >= 40",
        )
        .replace('\n', "\r\n");
    let broken = correct.replace("if amount >= 40", "if amount > 40");
    let start = broken.find(" > 40").unwrap() + 1;
    fs::write(&candidate, &broken).unwrap();
    let mut suggestion = answer(">=");
    suggestion["threshold_index"] = json!(1);
    fs::write(&reply, suggestion.to_string()).unwrap();
    let data = report(
        command(&candidate, "FEE-02").arg("--recorded").arg(reply),
        0,
    );
    assert_eq!(data["original"]["results"][1]["outcome"], "refuted");
    assert_eq!(
        data["edit"],
        json!({
            "previous": ">", "operator": ">=", "byte_start": start, "byte_end": start+1
        })
    );
    assert_eq!(
        data["replacement"]["candidate"]["sha256"],
        format!("{:x}", Sha256::digest(correct))
    );
    assert_eq!(data["witnesses"][0]["inputs"]["amount"], "40");
    assert_eq!(data["witnesses"][0]["resolved"], true);
    assert_eq!(fs::read_to_string(candidate).unwrap(), broken);
}

#[test]
fn a_compiled_violation_of_a_draft_cannot_request_advice() {
    let dir = tempfile::tempdir().unwrap();
    let mut spec: Value =
        serde_json::from_str(include_str!("../../../examples/fees/spec.json")).unwrap();
    spec["requirements"][0]["approved"] = json!(false);
    fs::write(dir.path().join("spec.json"), spec.to_string()).unwrap();
    fs::write(
        dir.path().join("before.rs"),
        include_bytes!("../../../examples/fees/before.rs"),
    )
    .unwrap();
    // Break FEE-02 as well, so a failed overall decision cannot stand in
    // for checking the approval bit on our selected FEE-01 witness.
    fs::write(dir.path().join("threshold.rs"), BAD.replace(" >= ", " < ")).unwrap();
    let data = report(
        command("threshold.rs", "FEE-01")
            .current_dir(dir.path())
            .arg("--session")
            .arg(dir.path()),
        2,
    );
    assert_eq!(data["target"], "rust_advice");
    assert_eq!(data["original"]["results"][0]["outcome"], "refuted");
    assert_eq!(data["original"]["results"][0]["approved"], false);
    assert_eq!(data["original"]["decision"], "fail");
    assert_eq!(data["original"]["results"][1]["outcome"], "refuted");
    assert!(data.get("prompt").is_none());
    assert!(data["replacement"].is_null());
}
