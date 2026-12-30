//! Tests use disposable repositories. Neither the working tree nor a proposed
//! manifest is trusted as the source of the comparison.
#[path = "revisions/audit.rs"]
mod audit;
#[path = "revisions/ci.rs"]
mod ci;
#[path = "revisions/fallible.rs"]
mod fallible;
#[path = "revisions/graph_sources.rs"]
mod graph_sources;
#[path = "revisions/impact.rs"]
mod impact;
#[path = "revisions/modules.rs"]
mod modules;
#[path = "revisions/policy.rs"]
mod policy;
#[path = "revisions/repository.rs"]
mod repository;
#[path = "revisions/starter.rs"]
mod starter;
#[path = "revisions/state_policy.rs"]
mod state_policy;

use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");
const BASE: &[u8] = include_bytes!("../../../examples/fees/before.rs");
const GOOD: &[u8] = include_bytes!("../../../examples/fees/after.rs");
const EQUIVALENT: &[u8] = include_bytes!("../../../examples/fees/equivalent.rs");
const REGRESSION: &[u8] = include_bytes!("../../../examples/fees/threshold.rs");

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_CONFIG_GLOBAL", "")
        .current_dir(dir)
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn commit(dir: &Path) -> String {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-qm", "synthetic"]);
    git(dir, &["rev-parse", "HEAD"])
}

fn setup() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "base"]);
    fs::write(dir.path().join("policy.json"), SPEC).unwrap();
    fs::write(dir.path().join("fee.rs"), BASE).unwrap();
    let base = commit(dir.path());
    git(dir.path(), &["checkout", "-qb", "proposal"]);
    (dir, base)
}

fn revisions(dir: &Path, base: &str, candidate: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_parallax"));
    command.arg("revisions").arg("--repo").arg(dir).args([
        "--base",
        base,
        "--candidate",
        candidate,
        "--spec",
        "policy.json",
        "--path",
        "fee.rs",
    ]);
    command
}

fn run(cmd: &mut Command, expected: i32) -> Value {
    let output = cmd.output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(expected),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["exit_code"], expected);
    report
}

fn compare(source: &[u8], expected: i32, report: &Value) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("spec"), SPEC).unwrap();
    fs::write(dir.path().join("base"), BASE).unwrap();
    fs::write(dir.path().join("candidate"), source).unwrap();
    let direct = run(
        Command::new(env!("CARGO_BIN_EXE_parallax"))
            .current_dir(dir.path())
            .args([
                "compare",
                "--spec",
                "spec",
                "--base",
                "base",
                "--candidate",
                "candidate",
                "--format",
                "json",
            ]),
        expected,
    );
    assert_eq!(report["target"], "git_revisions");
    assert_eq!(report["version"], 1);
    assert_eq!(report["decision"], direct["decision"]);
    assert_eq!(report["comparison"]["results"], direct["results"]);
    assert_eq!(report["spec"]["sha256"], direct["spec_sha256"]);
    for role in ["base", "candidate"] {
        assert_eq!(report[role]["sha256"], direct[role]["sha256"]);
    }
}

#[test]
fn identical_and_rewritten_files_agree_with_direct_comparisons() {
    let (repo, base) = setup();
    let dir = repo.path();
    // Even identical sources fail an intended change when a discount is required.
    let identical = run(&mut revisions(dir, &base, &base), 1);
    assert_eq!(identical["base"], identical["candidate"]);
    compare(BASE, 1, &identical);
    for source in [GOOD, EQUIVALENT] {
        fs::write(dir.join("fee.rs"), source).unwrap();
        let candidate = commit(dir);
        let report = run(&mut revisions(dir, "refs/heads/base", "HEAD"), 0);
        assert_eq!(report["spec"]["commit"], base);
        assert_eq!(report["candidate"]["commit"], candidate);
        compare(source, 0, &report);
    }
}

#[test]
fn renamed_regression_uses_pinned_policy_and_preserves_dirty_checkout() {
    let (repo, base) = setup();
    let dir = repo.path();
    fs::rename(dir.join("fee.rs"), dir.join("new fee.rs")).unwrap();
    fs::write(dir.join("new fee.rs"), REGRESSION).unwrap();
    fs::write(
        dir.join("policy.json"),
        include_bytes!("../../../examples/fees/weakened.json"),
    )
    .unwrap();
    let candidate = commit(dir);
    fs::write(dir.join("new fee.rs"), GOOD).unwrap();
    git(dir, &["add", "new fee.rs"]);
    fs::write(dir.join("policy.json"), "broken").unwrap();
    fs::write(dir.join("fee.rs"), GOOD).unwrap();
    let before = git(dir, &["status", "--porcelain"]);
    git(dir, &["replace", &candidate, &base]);
    let report = run(
        revisions(dir, &base, &candidate).args(["--candidate-path", "new fee.rs"]),
        1,
    );
    assert_eq!(report["base"]["commit"], base);
    assert_eq!(report["candidate"]["path"], "new fee.rs");
    assert_eq!(
        report["candidate"]["blob"],
        git(dir, &["rev-parse", "HEAD:new fee.rs"])
    );
    assert_eq!(
        report["spec"]["blob"],
        git(dir, &["rev-parse", "base:policy.json"])
    );
    assert_eq!(report["comparison"]["results"][0]["outcome"], "refuted");
    compare(REGRESSION, 1, &report);
    assert_eq!(before, git(dir, &["status", "--porcelain"]));
    assert_eq!(fs::read(dir.join("new fee.rs")).unwrap(), GOOD);
    assert_eq!(fs::read(dir.join("policy.json")).unwrap(), b"broken");
    assert_eq!(git(dir, &["rev-parse", "HEAD"]), candidate);
}

#[test]
fn deletions_missing_commits_and_invalid_paths_cannot_fall_back_to_local_files() {
    let (repo, base) = setup();
    let dir = repo.path();
    fs::rename(dir.join("fee.rs"), dir.join("other.rs")).unwrap();
    commit(dir);
    fs::write(dir.join("fee.rs"), GOOD).unwrap();
    // A missing fully-qualified ref can match a different, prefixed branch
    // in Git's revision parser. That fallback must never supply a policy.
    git(dir, &["branch", "refs/heads/absent", &base]);
    for rev in [
        "HEAD",
        "refs/heads/absent",
        "HEAD:other.rs",
        "HEAD~1",
        &"a".repeat(40),
    ] {
        let report = run(&mut revisions(dir, &base, rev), 2);
        assert_eq!(report["decision"], "incomplete");
        assert!(report["diagnostic"].is_string() && report["comparison"].is_null());
    }
    for path in [
        "../fee.rs",
        "./other.rs",
        "other.rs/",
        "/other.rs",
        "*.rs",
        ":(glob)*.rs",
    ] {
        let report = run(
            revisions(dir, &base, "HEAD").args(["--candidate-path", path]),
            2,
        );
        assert!(report["comparison"].is_null());
    }
}

#[test]
fn infrastructure_failures_are_distinct_from_unresolved_inputs() {
    let (repo, base) = setup();
    let report = run(revisions(repo.path(), &base, "HEAD").env("PATH", ""), 3);
    assert_eq!(report["decision"], "error");
    assert!(report["comparison"].is_null());
}

#[cfg(unix)]
#[test]
fn symlink_and_large_blob_are_rejected_before_compilation() {
    let (repo, base) = setup();
    let dir = repo.path();
    std::os::unix::fs::symlink("fee.rs", dir.join("link.rs")).unwrap();
    fs::write(dir.join("large.rs"), vec![b' '; 1024 * 1024 + 1]).unwrap();
    commit(dir);
    for (path, exit) in [("link.rs", 2), ("large.rs", 3)] {
        let report = run(
            revisions(dir, &base, "HEAD").args(["--candidate-path", path]),
            exit,
        );
        assert_eq!(report["comparison"], json!(null));
    }
}
