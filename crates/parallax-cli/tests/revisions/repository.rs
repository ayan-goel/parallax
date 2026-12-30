//! A consumer repo with no verifier sources and no build scripts.
use super::{commit, git, run, BASE, GOOD, REGRESSION, SPEC};
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn setup() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fallible");
    fs::write(d.join(".parallax.json"),json!({"version":1,"checks":[
        {"id":"fee","kind":"function","spec":"fee.json","path":"fee.rs"},
        {"id":"send","kind":"result","spec":"policy.json","path":"old.rs","candidate_path":"new.rs","trait_file":"api.rs"}
    ]}).to_string()).unwrap();
    fs::write(d.join("fee.rs"), BASE).unwrap();
    fs::write(d.join("fee.json"), SPEC).unwrap();
    for (from, to) in [
        ("errors.json", "policy.json"),
        ("contract/lib.rs", "api.rs"),
        ("contract/original.rs", "old.rs"),
    ] {
        fs::copy(root.join(from), d.join(to)).unwrap();
    }
    let base = commit(d);
    git(d, &["mv", "old.rs", "new.rs"]);
    fs::copy(root.join("contract/proposed.rs"), d.join("new.rs")).unwrap();
    fs::write(d.join("fee.rs"), GOOD).unwrap();
    (dir, base)
}
fn command(dir: &Path, base: &str, candidate: &str) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_parallax"));
    c.arg("check-repo").arg("--repo").arg(dir).args([
        "--base",
        base,
        "--candidate",
        candidate,
        "--format",
        "json",
    ]);
    c
}

#[test]
fn account_for_every_check_and_replay_success_and_failure() {
    for (code, source) in [(0, GOOD), (1, REGRESSION)] {
        let (dir, base) = setup();
        let d = dir.path();
        fs::write(d.join("fee.rs"), source).unwrap();
        let tip = commit(d);
        fs::write(d.join("fee.rs"), "local changes").unwrap();
        fs::write(d.join(".parallax.json"), "local changes").unwrap();
        let status = git(d, &["status", "--porcelain"]);
        let mut report = run(&mut command(d, &base, "HEAD"), code);
        assert_eq!(report["checks"].as_array().unwrap().len(), 2);
        assert_eq!(report["checks"][0]["exit_code"], code);
        assert_eq!(report["checks"][1]["exit_code"], 0);
        assert_eq!(report["checks"][1]["report"]["trait_file"]["commit"], base);
        assert_eq!(report["candidate"], tip);
        assert_eq!(report["uncovered_rust"], json!([]));
        assert_eq!(git(d, &["status", "--porcelain"]), status);
        let file = d.join("report");
        let save = |v: &Value| fs::write(&file, serde_json::to_vec(v).unwrap()).unwrap();
        save(&report);
        let audit = || {
            let mut c = command(d, &base, &tip);
            c.arg("--audit").arg(&file);
            c
        };
        let replay = run(&mut audit(), 0);
        assert_eq!(replay["saved_exit_code"], code);
        assert_eq!(replay["checks"].as_array().unwrap().len(), 2);
        for ptr in [
            "/exit_code",
            "/checks/0/id",
            "/checks/1/report/comparison/samples/0/observed/0/ok",
            "/uncovered_rust",
        ] {
            let mut altered = report.clone();
            *altered.pointer_mut(ptr).unwrap() = Value::Null;
            save(&altered);
            assert!(run(&mut audit(), 2)["saved_exit_code"].is_null());
        }
        report["checks"].as_array_mut().unwrap().pop();
        save(&report);
        run(&mut audit(), 2);
    }
}

#[test]
fn unlisted_source_and_proposed_controls_cannot_disappear() {
    let (dir, base) = setup();
    let d = dir.path();
    fs::write(d.join("other :: rule.rs"), "unlisted").unwrap();
    for file in [".parallax.json", "fee.json", "api.rs"] {
        fs::write(d.join(file), "changed").unwrap();
    }
    let tip = commit(d);
    let report = run(&mut command(d, &base, &tip), 2);
    assert_eq!(
        report["changed_controls"],
        json!([".parallax.json", "api.rs", "fee.json"])
    );
    assert_eq!(report["uncovered_rust"], json!(["other :: rule.rs"]));
    assert!(report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .all(|v| v["exit_code"] == 0));
    let text = Command::new(env!("CARGO_BIN_EXE_parallax"))
        .arg("check-repo")
        .arg("--repo")
        .arg(d)
        .args(["--base", &base, "--candidate", &tip])
        .output()
        .unwrap();
    assert_eq!(text.status.code(), Some(2));
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains("FEE-01") && text.contains("SEND-03") && !text.contains("::"));
}

#[test]
fn missing_source_never_skips_another_check_and_failure_has_priority() {
    let (dir, base) = setup();
    let d = dir.path();
    git(d, &["rm", "-f", "new.rs"]);
    fs::write(d.join("fee.rs"), REGRESSION).unwrap();
    let tip = commit(d);
    fs::write(d.join("new.rs"), "local fallback").unwrap();
    let report = run(&mut command(d, &base, &tip), 1);
    assert_eq!(report["checks"][0]["exit_code"], 1);
    assert_eq!(report["checks"][1]["exit_code"], 2);
    assert!(report["checks"][1]["report"].is_null());
    run(command(d, &base, &tip).env("PATH", ""), 3);
}

#[test]
fn changing_both_sides_of_a_rename_does_not_cover_the_old_path() {
    let (dir, base) = setup();
    let d = dir.path();
    fs::write(d.join("old.rs"), "extra source").unwrap();
    fs::write(d.join("notes.md"), "unrelated").unwrap();
    let tip = commit(d);
    let report = run(&mut command(d, &base, &tip), 2);
    assert_eq!(report["uncovered_rust"], json!(["old.rs"]));
    assert_eq!(report["changed_files"], 4);
    let saved = d.join("record");
    fs::write(&saved, serde_json::to_vec(&report).unwrap()).unwrap();
    let replay = run(command(d, &base, &tip).arg("--audit").arg(&saved), 0);
    assert_eq!(replay["saved_exit_code"], 2);
    let expired = run(command(d, &base, &tip).args(["--timeout-ms", "0"]), 2);
    assert!(expired["checks"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["exit_code"] == 2));
    fs::write(&saved, serde_json::to_vec(&expired).unwrap()).unwrap();
    run(
        command(d, &base, &tip)
            .args(["--timeout-ms", "0", "--audit"])
            .arg(&saved),
        2,
    );
}

#[test]
fn configuration_is_required_at_the_selected_base_even_when_it_exists_locally() {
    let (dir, base) = setup();
    let d = dir.path();
    let tip = commit(d);
    fs::copy(d.join(".parallax.json"), d.join("untracked.json")).unwrap();
    let doc = run(
        command(d, &base, &tip).args(["--config", "untracked.json"]),
        2,
    );
    assert!(doc["checks"].is_null());
    assert!(doc["diagnostic"]
        .as_str()
        .unwrap()
        .contains("base configuration"));
}
