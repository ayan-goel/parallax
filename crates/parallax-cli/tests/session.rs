//! In-session agent tasks use private caller-owned files and no provider login.
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const DRAFT: &str = include_str!("../../../examples/agents/draft.json");

fn session(dir: &Path, name: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"))
        .args([name, "--session"])
        .arg(dir);
    cmd
}

fn draft(dir: &Path) -> Command {
    let mut cmd = session(dir, "draft");
    cmd.env("PATH", "")
        .args(["--context", "agents/context.txt"]);
    cmd
}

fn advise(dir: &Path, model: impl AsRef<Path>, id: &str) -> Command {
    let mut cmd = session(dir, "advise");
    cmd.args(["--spec", "fees/spec.json", "--model"])
        .arg(model.as_ref())
        .args(["--id", id]);
    cmd
}

fn run(cmd: &mut Command, exit: i32) -> Output {
    let out = cmd.output().unwrap();
    assert_eq!(out.status.code(), Some(exit), "{out:?}");
    out
}

fn report(cmd: &mut Command, exit: i32) -> Value {
    let out = run(cmd, exit);
    let json: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{out:?}"));
    assert_eq!(json["release_authority"], false);
    json
}

fn request(cmd: &mut Command, dir: &Path, role: &str) -> PathBuf {
    let task = report(cmd, 2);
    assert_eq!(task["status"], "awaiting_response");
    assert_eq!(task["role"], role);
    assert!(!task["prompt"].as_str().unwrap().trim().is_empty());
    let name = task["response_file"].as_str().unwrap();
    let digest = name
        .strip_prefix(&format!("{role}-"))
        .unwrap()
        .strip_suffix(".json")
        .unwrap();
    assert_eq!(digest.len(), 64);
    assert!(digest.bytes().all(|b| b.is_ascii_hexdigit()));
    dir.join(name)
}

#[test]
fn context_and_proposal_changes_invalidate_their_responses() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let mut cmd = draft(dir);
    let author = request(&mut cmd, dir, "author");
    assert!(!author.exists());
    fs::write(&author, DRAFT).unwrap();
    let critic = request(&mut cmd, dir, "critic");
    fs::write(
        &critic,
        include_str!("../../../examples/agents/critic.json"),
    )
    .unwrap();
    let result = report(&mut cmd, 0);
    assert_eq!(result["provider"], "session");
    assert_eq!(result["status"], "draft");
    assert_eq!(result["critique"]["status"], "draft");
    assert_eq!(
        result["proposal"]["spec"]["requirements"][0]["approved"],
        false
    );

    fs::write(
        &author,
        DRAFT.replace("Preserve the prior", "Keep the prior"),
    )
    .unwrap();
    assert_ne!(request(&mut cmd, dir, "critic"), critic);

    // A final newline changes the exact input bytes even if line numbering is unchanged.
    let context = dir.join("context.txt");
    let source = include_str!("../../../examples/agents/context.txt");
    fs::write(&context, source.strip_suffix('\n').unwrap()).unwrap();
    let mut changed = session(dir, "draft");
    changed.env("PATH", "").arg("--context").arg(context);
    assert_ne!(request(&mut changed, dir, "author"), author);
}

#[test]
fn retain_ids_rejects_dropped_or_renamed_claims_before_critique_but_allows_additions() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let mut cmd = draft(dir);
    cmd.args(["--retain-ids", "agents/draft.json"]);
    let author = request(&mut cmd, dir, "author");
    let mut reply: Value = serde_json::from_str(DRAFT).unwrap();
    reply["spec"]["requirements"].as_array_mut().unwrap().pop();
    reply["annotations"].as_array_mut().unwrap().pop();
    for bad in [
        serde_json::to_string(&reply).unwrap(),
        DRAFT.replace("FEE-02", "FEE-03"),
    ] {
        fs::write(&author, bad).unwrap();
        let out = run(&mut cmd, 2);
        assert!(!String::from_utf8_lossy(&out.stdout).contains("awaiting_response"));
    }

    // The full two-ID proposal may extend a baseline containing just FEE-01.
    let previous = dir.join("previous.json");
    fs::write(&previous, serde_json::to_vec(&reply).unwrap()).unwrap();
    let mut extend = draft(dir);
    extend.arg("--retain-ids").arg(&previous);
    let new_author = request(&mut extend, dir, "author");
    assert_ne!(new_author, author);
    fs::write(&new_author, DRAFT).unwrap();
    request(&mut extend, dir, "critic");
}

#[test]
fn advice_is_bound_to_the_model_and_target_and_rechecked_locally() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let mut plan = advise(dir, "fees/correct.json", "FEE-04");
    let path = request(&mut plan, dir, "advisor");
    fs::write(
        &path,
        include_str!("../../../examples/agents/plan-advice.json"),
    )
    .unwrap();
    let checked = report(&mut plan, 0);
    assert_eq!(checked["provider"], "session");
    assert_eq!(checked["original"], checked["check"]["original"]);
    assert_eq!(checked["check"]["exit_code"], 0);

    // An equivalent model with different bytes still requires a new answer.
    let changed_model = dir.join("correct.json");
    fs::write(
        &changed_model,
        concat!(include_str!("../../../examples/fees/correct.json"), " "),
    )
    .unwrap();
    let mut same_outcome = advise(dir, &changed_model, "FEE-04");
    assert_ne!(request(&mut same_outcome, dir, "advisor"), path);

    let mut changed_id = advise(dir, "fees/correct.json", "FEE-01");
    let other = request(&mut changed_id, dir, "advisor");
    assert_ne!(other, path);
    let mut repair = advise(dir, "fees/threshold.json", "FEE-01");
    let new_path = request(&mut repair, dir, "advisor");
    assert_ne!(other, new_path);
    fs::write(&new_path, b"{}").unwrap();
    let invalid = report(&mut repair, 2);
    assert_eq!(invalid["original"]["decision"], "fail");
    assert!(invalid["check"].is_null());
    fs::write(
        &new_path,
        include_str!("../../../examples/agents/repair-advice.json"),
    )
    .unwrap();
    let repaired = report(&mut repair, 0);
    assert_eq!(repaired["original"]["decision"], "fail");
    assert_eq!(repaired["check"]["replacement"]["decision"], "pass");
}

fn assert_advisor_file_error(cmd: &mut Command, provider: &str) {
    let result = report(cmd, 3);
    assert_eq!(result["provider"], provider);
    assert_eq!(result["exit_code"], 3);
    assert!(result["diagnostic"]
        .as_str()
        .is_some_and(|s| !s.trim().is_empty()));
    assert_eq!(result.get("advice"), Some(&Value::Null));
    assert_eq!(result.get("check"), Some(&Value::Null));
    let original = &result["original"];
    assert_eq!(original["decision"], "fail");
    assert_eq!(original["exit_code"], 1);
    let claims = original["results"].as_array().unwrap();
    assert_eq!(claims.len(), 5);
    let target = claims.iter().find(|c| c["id"] == "FEE-01").unwrap();
    assert_eq!(target["outcome"], "refuted");
    assert!(target["witness"].is_object());
}

#[test]
fn advisor_preserves_original_on_missing_recording() {
    let temp = tempfile::tempdir().unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"))
        .args([
            "advise",
            "--spec",
            "fees/spec.json",
            "--model",
            "fees/threshold.json",
        ])
        .args(["--id", "FEE-01", "--recorded"])
        .arg(temp.path().join("missing.json"));
    assert_advisor_file_error(&mut cmd, "recorded");
}

#[test]
fn advisor_preserves_original_on_invalid_session_directory() {
    let mut cmd = advise(Path::new("fees/spec.json"), "fees/threshold.json", "FEE-01");
    assert_advisor_file_error(&mut cmd, "session");
}

#[test]
fn advisor_preserves_original_on_oversized_reply() {
    let temp = tempfile::tempdir().unwrap();
    let mut cmd = advise(temp.path(), "fees/threshold.json", "FEE-01");
    let path = request(&mut cmd, temp.path(), "advisor");
    fs::write(path, vec![b' '; 65537]).unwrap();
    assert_advisor_file_error(&mut cmd, "session");
}

#[test]
fn invalid_responses_and_ambiguous_providers_fail_closed() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let mut cmd = draft(dir);
    let path = request(&mut cmd, dir, "author");
    fs::write(&path, b"{").unwrap();
    assert!(run(&mut cmd, 2).stdout.is_empty());
    fs::write(&path, vec![b' '; 65537]).unwrap();
    run(&mut cmd, 3);
    for mut cmd in [draft(dir), advise(dir, "fees/correct.json", "FEE-04")] {
        assert!(run(cmd.env("PATH", "").arg("--codex"), 2).stdout.is_empty());
    }
    run(
        draft(dir).args([
            "--recorded",
            "agents/draft.json",
            "--critique",
            "agents/critic.json",
        ]),
        2,
    );
}

#[test]
fn retention_requires_a_session_before_reading_context_or_starting_codex() {
    for args in [
        &["--codex"][..],
        &["--recorded", "author.json", "--critique", "critic.json"],
    ] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
        cmd.env("PATH", "")
            .args(["draft", "--context", "missing", "--retain-ids", "missing"])
            .args(args);
        let output = run(&mut cmd, 2);
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("--retain-ids"));
    }
}
