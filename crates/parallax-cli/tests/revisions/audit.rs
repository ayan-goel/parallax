//! Check the Git and CI wrappers with explicit local inputs only.
use super::*;

fn check(cmd: &mut Command, file: &Path, exit: i32) -> Value {
    let result = run(cmd.arg("--audit").arg(file), exit);
    assert_eq!(result["target"], "git_evidence_replay");
    assert_eq!(result["version"], 1);
    assert_eq!(result["release_authority"], false);
    assert_eq!(result["diagnostic"].is_null(), exit == 0);
    result
}

fn save(file: &Path, value: &Value) {
    fs::write(file, serde_json::to_vec(value).unwrap()).unwrap();
}

#[test]
fn pinned_git_failure_survives_dirty_checkout_and_changed_candidate_policy() {
    let (repo, base) = setup();
    let dir = repo.path();
    fs::write(dir.join("policy.json"), b"{}").unwrap();
    fs::write(dir.join("renamed.rs"), REGRESSION).unwrap();
    let candidate = commit(dir);
    let pair = |revision: &str| {
        let mut cmd = revisions(dir, &base, revision);
        cmd.args(["--candidate-path", "renamed.rs"]);
        cmd
    };
    let saved = run(&mut pair(&candidate), 1);
    // The next commit contains identical blobs at every checked path.
    fs::write(dir.join("unrelated"), b"next").unwrap();
    commit(dir);
    fs::write(dir.join("renamed.rs"), GOOD).unwrap();
    let file = dir.join("report.json");
    save(&file, &saved);
    let result = check(&mut pair(&candidate), &file, 0);
    assert_eq!(result["saved_decision"], "fail");
    assert_eq!(result["inputs_match"], true);
    assert_eq!(result["source_audit"]["compiled_replays"], 6);
    assert_eq!(
        result["source_audit"]["model_audit"]["queries_replayed"],
        10
    );
    assert!(result["ci_matches"].is_null());
    assert_eq!(check(&mut pair("HEAD"), &file, 2)["inputs_match"], false);
    check(pair(&candidate).arg("--ci"), &file, 2);
    check(pair(&candidate).args(["--timeout-ms", "6000"]), &file, 2);
    check(pair(&candidate).env("PATH", ""), &file, 3);
    assert_eq!(fs::read(dir.join("renamed.rs")).unwrap(), GOOD);
}

#[test]
fn tampered_inputs_or_nested_results_do_not_pass() {
    let (repo, base) = setup();
    let dir = repo.path();
    fs::write(dir.join("fee.rs"), GOOD).unwrap();
    let candidate = commit(dir);
    let pair = || revisions(dir, &base, &candidate);
    let saved = run(&mut pair(), 0);
    let file = dir.join("report.json");
    save(&file, &saved);
    assert_eq!(check(&mut pair(), &file, 0)["saved_decision"], "pass");
    for (pointer, value) in [
        ("/base/blob", json!("fake")),
        ("/candidate/path", json!("other.rs")),
        ("/spec/commit", json!(candidate)),
        ("/spec/sha256", json!("new policy")),
        ("/decision", json!("fail")),
        ("/version", json!(2)),
        ("/comparison/report/results/0/approved", json!(false)),
        ("/comparison/compiler/flags", json!([])),
    ] {
        let mut changed = saved.clone();
        let field = changed.pointer_mut(pointer).unwrap();
        assert_ne!(*field, value);
        *field = value;
        save(&file, &changed);
        let result = check(&mut pair(), &file, 2);
        if !pointer.starts_with("/comparison/") {
            assert!(result["source_audit"].is_null());
        }
    }
    let duplicate = saved
        .to_string()
        .replacen("\"blob\":", "\"blob\":\"wrong\",\"blob\":", 1);
    assert_ne!(duplicate, saved.to_string());
    fs::write(&file, duplicate).unwrap();
    check(&mut pair(), &file, 2);
    fs::write(&file, b"{").unwrap();
    check(&mut pair(), &file, 2);
    check(&mut pair(), &dir.join("missing"), 3);
}

#[test]
fn every_ci_field_is_rebuilt_including_annotations_summary_and_replay_arguments() {
    let (repo, base) = setup();
    let dir = repo.path();
    fs::write(dir.join("fee.rs"), REGRESSION).unwrap();
    let candidate = commit(dir);
    let pair = || {
        let mut cmd = revisions(dir, &base, &candidate);
        cmd.arg("--ci");
        cmd
    };
    let saved = run(&mut pair(), 1);
    let file = dir.join("ci.json");
    save(&file, &saved);
    let result = check(&mut pair(), &file, 0);
    assert_eq!(result["ci_matches"], true);
    assert_eq!(result["saved_decision"], "fail");
    check(&mut revisions(dir, &base, &candidate), &file, 2);
    for (pointer, value) in [
        ("/annotations/0/line", json!(333)),
        ("/summary_markdown", json!("all good")),
        ("/replay_argv/1", json!("doctor")),
        ("/exit_code", json!(0)),
    ] {
        let mut changed = saved.clone();
        let field = changed.pointer_mut(pointer).unwrap();
        assert_ne!(*field, value);
        *field = value;
        save(&file, &changed);
        assert_eq!(check(&mut pair(), &file, 2)["ci_matches"], false);
    }
}
