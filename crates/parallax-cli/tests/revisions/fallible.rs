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

#[test]
fn trait_and_policy_are_protected_base_objects_and_the_local_tree_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let f = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fallible");
    git(d, &["init", "-q", "-b", "main"]);
    fs::copy(f.join("errors.json"), d.join("policy.json")).unwrap();
    fs::copy(f.join("contract/original.rs"), d.join("fee.rs")).unwrap();
    for name in ["lib.rs", "copy.rs"] {
        fs::copy(f.join("contract/lib.rs"), d.join(name)).unwrap();
    }
    let base = commit(d);
    fs::write(d.join("lib.rs"), "changed trait").unwrap();
    fs::write(d.join("policy.json"), "changed policy").unwrap();
    fs::copy(f.join("contract/regression.rs"), d.join("fee.rs")).unwrap();
    let tip = commit(d);
    fs::write(d.join("fee.rs"), "dirty checkout").unwrap();
    let make = |path: &str| {
        let mut cmd = revisions(d, &base, &tip);
        cmd.args(["--fallible", "--trait-file", path]);
        cmd
    };
    let report = run(&mut make("lib.rs"), 1);
    assert_eq!(report["version"], 2);
    assert_eq!(report["trait_file"]["commit"], base);
    assert_eq!(
        report["trait_file"]["sha256"],
        report["comparison"]["trait_sha256"]
    );
    let path = d.join("saved");
    fs::write(&path, serde_json::to_vec(&report).unwrap()).unwrap();
    let replay = run(make("lib.rs").arg("--audit").arg(&path), 0);
    assert_eq!(replay["source_audit"]["saved_exit_code"], 1);
    let wrong = run(make("copy.rs").arg("--audit").arg(&path), 2);
    assert!(wrong["source_audit"].is_null());
    run(
        revisions(d, &base, &tip)
            .arg("--fallible")
            .arg("--audit")
            .arg(&path),
        2,
    );
    let ordinary = revisions(d, &base, &tip)
        .args(["--trait-file", "lib.rs"])
        .output()
        .unwrap();
    assert_eq!(ordinary.status.code(), Some(2));
    assert!(ordinary.stdout.is_empty());
}
