//! Policy review and implementation verification must use the same immutable selections.
use super::{commit, git, revisions, run, setup, REGRESSION, SPEC};
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

const WEAK: &[u8] = include_bytes!("../../../../examples/fees/weakened.json");

fn command(dir: &Path, base: &str, candidate: &str, path: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.arg("review-spec").arg("--repo").arg(dir).args([
        "--base",
        base,
        "--candidate",
        candidate,
        "--baseline-spec",
        "policy.json",
        "--spec",
        path,
    ]);
    cmd
}

fn report(cmd: &mut Command, code: i32) -> Value {
    let report = run(cmd.args(["--format", "json"]), code);
    assert_eq!(report["target"], "git_spec_review");
    assert_eq!(report["version"], 1);
    assert_eq!(report["release_authority"], false);
    report
}

#[test]
fn compare_committed_policies_with_different_paths_and_ignore_the_checkout() {
    let (repo, base) = setup();
    let dir = repo.path();
    git(dir, &["mv", "policy.json", "new policy.json"]);
    let rename = commit(dir);
    let same = report(&mut command(dir, &base, &rename, "new policy.json"), 0);
    assert_eq!(same["base"]["blob"], same["candidate"]["blob"]);
    assert_eq!(same["base"]["commit"], base);
    assert_eq!(same["candidate"]["commit"], rename);
    assert_eq!(same["review"]["exit_code"], 0);
    fs::write(dir.join("new policy.json"), WEAK).unwrap();
    fs::write(dir.join("fee.rs"), REGRESSION).unwrap();
    let candidate = commit(dir);
    fs::write(dir.join("new policy.json"), SPEC).unwrap();
    git(dir, &["add", "new policy.json"]);
    fs::write(dir.join("policy.json"), SPEC).unwrap();
    let status = git(dir, &["status", "--porcelain"]);
    git(dir, &["replace", &candidate, &base]);
    let changed = report(
        &mut command(dir, "refs/heads/base", "HEAD", "new policy.json"),
        2,
    );
    assert_eq!(changed["candidate"]["path"], "new policy.json");
    assert_eq!(changed["candidate"]["commit"], candidate);
    assert_eq!(
        changed["candidate"]["blob"],
        git(dir, &["rev-parse", "HEAD:new policy.json"])
    );
    assert_eq!(
        changed["review"]["before_sha256"],
        changed["base"]["sha256"]
    );
    assert_eq!(
        changed["review"]["after_sha256"],
        changed["candidate"]["sha256"]
    );
    let claim = &changed["review"]["claims"][0];
    assert_eq!(claim["approval_retained"], false);
    assert_eq!(claim["checks"][1]["purpose"], "lost_coverage");
    assert_eq!(
        claim["checks"][1]["witness"]["inputs"]["monthly_volume"],
        "100000000"
    );
    let source = run(&mut revisions(dir, &base, &candidate), 1);
    assert_eq!(source["spec"], changed["base"]);
    assert_eq!(source["comparison"]["results"][0]["outcome"], "refuted");
    assert_eq!(git(dir, &["status", "--porcelain"]), status);
    let text = command(dir, &base, &candidate, "new policy.json")
        .output()
        .unwrap();
    let text = String::from_utf8(text.stdout).unwrap();
    for expected in ["Review required", "FEE-01", "100000000", &base, &candidate] {
        assert!(text.contains(expected), "{text}");
    }
}

#[test]
fn invalid_or_missing_policy_preserves_available_identities() {
    let (repo, base) = setup();
    let d = repo.path();
    fs::write(d.join("policy.json"), "{}").unwrap();
    let candidate = commit(d);
    fs::write(d.join("policy.json"), SPEC).unwrap();
    let invalid = report(&mut command(d, &base, &candidate, "policy.json"), 2);
    assert_eq!(invalid["candidate"]["commit"], candidate);
    assert!(invalid["review"].is_null());
    assert!(invalid["diagnostic"].is_string());
    for path in ["missing", "../policy.json", "policy.json/../policy.json"] {
        let missing = report(&mut command(d, &base, "HEAD", path), 2);
        assert!(missing["review"].is_null());
        assert_eq!(missing["base"]["commit"], base);
        assert!(missing["candidate"].is_null());
    }
    assert!(
        report(command(d, &base, "HEAD", "policy.json").env("PATH", ""), 3)["review"].is_null()
    );
}

#[test]
fn mark_added_deleted_and_edited_claims_separately_and_escape_runner_text() {
    let (repo, base) = setup();
    let d = repo.path();
    let mut policy: Value = serde_json::from_slice(SPEC).unwrap();
    policy["requirements"][1]["id"] = json!("NEW");
    policy["requirements"][2]["description"] = json!("::warning::untrusted ##[test]");
    fs::write(d.join("policy.json"), policy.to_string()).unwrap();
    commit(d);
    let output = command(d, &base, "HEAD", "policy.json")
        .args(["--format", "json"])
        .output()
        .unwrap();
    let raw = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(!raw.contains("::") && !raw.contains("##["));
    let doc: Value = serde_json::from_str(&raw).unwrap();
    let claims = &doc["review"]["claims"];
    assert_eq!(claims[1]["changes"], json!(["added"]));
    assert_eq!(claims[2]["changes"], json!(["description"]));
    assert_eq!(claims[5]["changes"], json!(["deleted"]));
    assert_eq!(claims[5]["id"], "FEE-02");
}

#[test]
fn partial_git_selection_cannot_read_working_tree_policies() {
    let (repo, _) = setup();
    for flags in [["--repo", "."], ["--base", "HEAD"], ["--candidate", "HEAD"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_parallax"))
            .current_dir(repo.path())
            .args([
                "review-spec",
                "--spec",
                "policy.json",
                "--baseline-spec",
                "policy.json",
            ])
            .args(flags)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn verify_a_saved_policy_change_only_at_the_pinned_objects() {
    let (repo, base) = setup();
    let dir = repo.path();
    fs::write(dir.join("policy.json"), WEAK).unwrap();
    let candidate = commit(dir);
    let saved = report(&mut command(dir, &base, &candidate, "policy.json"), 2);
    let path = dir.join("report");
    fs::write(&path, saved.to_string()).unwrap();
    let audit = |rev: &str, code: i32| {
        run(
            command(dir, &base, rev, "policy.json")
                .args(["--format", "json", "--audit"])
                .arg(&path),
            code,
        )
    };
    let checked = audit("HEAD", 0);
    assert_eq!(checked["target"], "git_spec_review_replay");
    assert_eq!(checked["release_authority"], false);
    assert_eq!(checked["review"]["saved_exit_code"], 2);
    assert_eq!(checked["review"]["queries_replayed"], 3);
    // HEAD advances but the two policy blobs stay identical.
    fs::write(dir.join("unrelated"), "change").unwrap();
    git(dir, &["add", "unrelated"]);
    git(dir, &["commit", "-qm", "unrelated edit"]);
    assert!(audit("HEAD", 2)["review"].is_null());
    audit(&candidate, 0);
    let mut edited = saved.clone();
    edited["review"]["claims"][0]["approval_retained"] = json!(true);
    fs::write(&path, edited.to_string()).unwrap();
    assert_eq!(audit(&candidate, 2)["review"]["queries_replayed"], 0);
    let mut forged = saved;
    forged["candidate"]["path"] = json!("other");
    fs::write(&path, forged.to_string()).unwrap();
    assert!(audit(&candidate, 2)["review"].is_null());
}
