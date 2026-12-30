//! Existing-session review never starts a provider. The rule and response stay private.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

const RULE: &str = "synthetic-rule: a 250 bps fee\n";
const REPLY: &str = r#"{"findings":[],"ambiguities":["Volume before the payment?"],"boundary_cases":["40 cents costs 1 cent."]}"#;

fn command(dir: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.env("PATH", "")
        .current_dir(dir)
        .args(["review", "rule.txt", "--session", "."]);
    cmd
}

fn run(cmd: &mut Command, expected: i32) -> Output {
    let result = cmd.output().unwrap();
    assert_eq!(result.status.code(), Some(expected), "{result:?}");
    result
}

fn request(dir: &Path) -> String {
    let result = run(&mut command(dir), 2);
    let task: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(task["target"], "agent_request");
    assert_eq!(task["role"], "reviewer");
    assert_eq!(task["status"], "awaiting_response");
    assert_eq!(task["release_authority"], false);
    let prompt = task["prompt"].as_str().unwrap();
    assert!(prompt.contains("synthetic-rule") && prompt.contains("boundary_cases"));
    let name = task["response_file"].as_str().unwrap();
    let digest = name
        .strip_prefix("reviewer-")
        .unwrap()
        .strip_suffix(".json")
        .unwrap();
    assert!(digest.len() == 64 && digest.bytes().all(|c| c.is_ascii_hexdigit()));
    name.to_owned()
}

#[test]
fn private_review_is_advisory_and_uses_the_exact_rule() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let rule = root.join("rule.txt");
    fs::write(&rule, RULE).unwrap();
    let file = request(root);
    assert!(!root.join(&file).exists());
    fs::write(root.join(&file), REPLY).unwrap();
    let result = run(&mut command(root), 0);
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(
        report,
        json!({
            "target":"rule_review", "version":1, "provider":"session", "status":"draft",
            "release_authority": false, "exit_code":0,
            "rule_sha256":format!("{:x}",Sha256::digest(RULE.as_bytes())),
            "findings":[], "ambiguities":["Volume before the payment?"],
            "boundary_cases":["40 cents costs 1 cent."]
        })
    );
    fs::write(&rule, RULE.trim_end()).unwrap();
    assert_ne!(file, request(root));
}

#[test]
fn malformed_responses_are_private_and_cannot_approve() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("rule.txt"), RULE).unwrap();
    let file = root.join(request(root));
    for bad in [
        r#"{"findings":["sensitive-reply"],"ambiguities":[],"boundary_cases":[],"approved":true}"#,
        r#"{"findings":[],"ambiguities":[],"boundary_cases":[]}"#,
        r#"{"findings":[" "],"ambiguities":[],"boundary_cases":["sensitive-reply"]}"#,
        r#"{"findings":[],"ambiguities":[],"boundary_cases":[],"status":"approved"}"#,
        r#"{"sensitive-reply":false}"#,
        r#"{"findings":[],"findings":["sensitive-reply"],"ambiguities":[],"boundary_cases":[]}"#,
    ] {
        fs::write(&file, bad).unwrap();
        let out = run(&mut command(root), 2);
        assert!(out.stdout.is_empty());
        let message = String::from_utf8(out.stderr).unwrap();
        assert!(!message.contains("synthetic-rule") && !message.contains("sensitive-reply"));
    }
    fs::write(&file, vec![b' '; 65537]).unwrap();
    assert!(run(&mut command(root), 3).stdout.is_empty());
    fs::write(root.join("rule.txt"), " ").unwrap();
    assert!(run(&mut command(root), 2).stdout.is_empty());
    fs::write(root.join("rule.txt"), vec![b'x'; 16385]).unwrap();
    assert!(run(&mut command(root), 3).stdout.is_empty());
}

#[cfg(unix)]
#[test]
fn session_errors_never_start_codex_even_when_installed() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let codex = root.join("codex");
    let canary = root.join("called");
    fs::write(&codex, "#!/bin/sh\n: > \"$0.called\"\nexit 1\n").unwrap();
    fs::set_permissions(&codex, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(root.join("rule.txt"), RULE).unwrap();
    let file = root.join(request(root));
    let mut cmd = command(root);
    cmd.env("PATH", root);
    run(&mut cmd, 2);
    fs::write(&canary, REPLY).unwrap();
    symlink(&canary, file).unwrap();
    let out = run(&mut cmd, 3);
    assert!(out.stdout.is_empty());
    assert!(!root.join("codex.called").exists());
    // The same binary is detected by the unchanged direct-provider mode.
    let mut direct = Command::new(env!("CARGO_BIN_EXE_parallax"));
    direct
        .current_dir(root)
        .env("PATH", root)
        .args(["review", "rule.txt"]);
    run(&mut direct, 3);
    assert!(root.join("codex.called").exists());
}
