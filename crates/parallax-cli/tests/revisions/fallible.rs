use super::{commit, git, revisions, run};
use std::{fs, path::Path};

const POLICY: &str = include_str!("../../../../examples/fallible/debit.json");
const BASE: &str = include_str!("../../../../examples/fallible/debit.rs");
const BAD: &str = include_str!("../../../../examples/fallible/regression.rs");
const GOOD: &str = include_str!("../../../../examples/fallible/guarded.rs");

fn setup(after: &str) -> (tempfile::TempDir, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    fs::write(d.join("policy.json"), POLICY).unwrap();
    fs::write(d.join("fee.rs"), BASE).unwrap();
    let base = commit(d);
    git(d, &["mv", "fee.rs", "moved :: debit.rs"]);
    fs::write(d.join("moved :: debit.rs"), after).unwrap();
    fs::write(d.join("copy.rs"), after).unwrap();
    fs::write(d.join("policy.json"), "a proposal cannot choose the policy").unwrap();
    let tip = commit(d);
    fs::write(d.join("moved :: debit.rs"), "uncommitted").unwrap();
    fs::write(d.join("fee.rs"), "untracked").unwrap();
    (dir, base, tip)
}
fn check(d: &Path, base: &str, tip: &str, path: &str) -> std::process::Command {
    let mut c = revisions(d, base, tip);
    c.args(["--fallible", "--candidate-path", path]);
    c
}

#[test]
fn original_policy_governs_a_renamed_method_and_audit_requires_exact_commits() {
    for (after, exit) in [(BAD, 1), (GOOD, 0)] {
        let (dir, base, tip) = setup(after);
        let d = dir.path();
        let path = "moved :: debit.rs";
        let status = git(d, &["status", "--porcelain"]);
        let report = run(&mut check(d, &base, "HEAD", path), exit);
        assert_eq!(report["target"], "git_fallible_rust");
        assert_eq!(report["release_authority"], false);
        assert_eq!(report["base"]["commit"], base);
        assert_eq!(report["spec"]["commit"], base);
        assert_eq!(report["candidate"]["commit"], tip);
        assert_eq!(report["candidate"]["path"], path);
        assert_eq!(
            report["spec"]["sha256"],
            report["comparison"]["spec_sha256"]
        );
        assert_eq!(report["comparison"]["exit_code"], exit);
        assert_eq!(git(d, &["status", "--porcelain"]), status);
        let saved = d.join("report");
        fs::write(&saved, serde_json::to_vec(&report).unwrap()).unwrap();
        git(d, &["commit", "--allow-empty", "-qm", "same tree"]);
        let audit = run(check(d, &base, &tip, path).arg("--audit").arg(&saved), 0);
        assert_eq!(audit["source_audit"]["saved_exit_code"], exit);
        assert_eq!(audit["source_audit"]["verification"]["queries_replayed"], 6);
        for (rev, name) in [("HEAD", path), (&tip, "copy.rs")] {
            let wrong = run(check(d, &base, rev, name).arg("--audit").arg(&saved), 2);
            assert!(wrong["source_audit"].is_null());
        }
        run(revisions(d, &base, &tip).arg("--audit").arg(&saved), 2);
        let mut forged = report;
        forged["exit_code"] = serde_json::json!(1 - exit);
        fs::write(&saved, serde_json::to_vec(&forged).unwrap()).unwrap();
        run(check(d, &base, &tip, path).arg("--audit").arg(&saved), 2);
    }
}

#[test]
fn no_local_fallback_or_ordinary_ci_rendering() {
    let (dir, base, tip) = setup(GOOD);
    let d = dir.path();
    let missing = run(&mut check(d, &base, &tip, "fee.rs"), 2);
    assert!(missing["comparison"].is_null());
    let tool = run(check(d, &base, &tip, "fee.rs").env("PATH", ""), 3);
    assert_eq!(tool["release_authority"], false);
    let output = check(d, &base, &tip, "fee.rs")
        .arg("--ci")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}
