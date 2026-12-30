//! A proposed graph or a dirty working tree cannot replace the selected policy.
use super::{commit, git, run};
use serde_json::json;
use std::{fs, path::Path, process::Command};

fn setup() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/graph");
    fs::create_dir(d.join("helpers")).unwrap();
    for path in [
        "payment.json",
        "caller.rs",
        "helpers/cap.rs",
        "helpers/merchant.rs",
        "helpers/reserve.rs",
        "helpers/sum.rs",
    ] {
        fs::copy(root.join(path), d.join(path)).unwrap();
    }
    let base = commit(d);
    (dir, base)
}

fn check(d: &Path, base: &str, candidate: &str, cap: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.arg("check-graph-sources").arg("--repo").arg(d).args([
        "--base",
        base,
        "--candidate",
        candidate,
        "--graph",
        "payment.json",
        "--caller",
        "caller.rs",
        "--helper",
        "RESERVE=helpers/reserve.rs",
        "--helper",
        "MERCHANT=helpers/merchant.rs",
        "--helper",
        "SUM=helpers/sum.rs",
        "--helper",
        &format!("CAP={cap}"),
    ]);
    cmd
}

#[test]
fn bind_the_graph_to_the_base_and_each_source_to_the_proposal() {
    let (dir, base) = setup();
    let d = dir.path();
    let renamed = "helpers/bad cap.rs";
    git(d, &["mv", "helpers/cap.rs", renamed]);
    let correct = fs::read_to_string(d.join(renamed)).unwrap();
    fs::write(d.join(renamed), correct.replace("{ 10_000 }", "{ 9_999 }")).unwrap();
    fs::write(d.join("payment.json"), "candidate policy must be ignored").unwrap();
    let candidate = commit(d);
    fs::write(d.join(renamed), correct).unwrap();
    fs::write(d.join("caller.rs"), "dirty").unwrap();
    let status = git(d, &["status", "--porcelain"]);
    let mut report = run(&mut check(d, &base, "HEAD", renamed), 1);
    assert_eq!(report["version"], 2);
    assert_eq!(report["git"]["graph"]["commit"], base);
    assert_eq!(
        report["git"]["graph"]["sha256"],
        report["graph"]["graph_sha256"]
    );
    assert_eq!(report["git"]["caller"]["commit"], candidate);
    assert_eq!(
        report["git"]["caller"]["sha256"],
        report["caller"]["source_sha256"]
    );
    assert_eq!(report["git"]["helpers"]["CAP"]["path"], renamed);
    assert_eq!(
        report["git"]["helpers"]["CAP"]["blob"],
        git(d, &["rev-parse", &format!("HEAD:{renamed}")])
    );
    for id in ["CAP", "RESERVE", "MERCHANT", "SUM"] {
        let identity = &report["git"]["helpers"][id];
        assert_eq!(identity["commit"], candidate);
        assert_eq!(
            identity["sha256"],
            report["helpers"][id]["check"]["source_sha256"]
        );
    }
    assert_eq!(
        report["helpers"]["CAP"]["check"]["observations"][2]["compiled"],
        "9999"
    );
    assert_eq!(git(d, &["status", "--porcelain"]), status);
    let saved = d.join("report");
    fs::write(&saved, report.to_string()).unwrap();
    commit(d);
    let result = run(
        check(d, &base, &candidate, renamed)
            .arg("--audit")
            .arg(&saved),
        0,
    );
    assert_eq!(result["saved_exit_code"], 1);
    assert_eq!(result["version"], 2);
    assert_eq!(result["git"], report["git"]);
    let moved = run(
        check(d, &base, "HEAD", renamed).arg("--audit").arg(&saved),
        2,
    );
    assert!(moved["graph_audit"].is_null());
    report["git"]["helpers"]["CAP"]["blob"] = json!("edited");
    fs::write(&saved, report.to_string()).unwrap();
    let altered = run(
        check(d, &base, &candidate, renamed)
            .arg("--audit")
            .arg(&saved),
        2,
    );
    assert!(altered["graph_audit"].is_null());
}

#[test]
fn reject_equal_bytes_at_another_path_or_commit_and_a_local_downgrade() {
    let (dir, base) = setup();
    let d = dir.path();
    let cap = "helpers/cap.rs";
    fs::copy(d.join(cap), d.join("copy")).unwrap();
    let candidate = commit(d);
    let report = run(&mut check(d, &base, &candidate, cap), 0);
    let path = d.join("record");
    fs::write(&path, report.to_string()).unwrap();
    for (revision, name) in [(&base, cap), (&candidate, "copy")] {
        let audit = run(check(d, &base, revision, name).arg("--audit").arg(&path), 2);
        assert!(audit["graph_audit"].is_null());
    }
    let local = run(
        Command::new(env!("CARGO_BIN_EXE_parallax"))
            .current_dir(d)
            .args([
                "check-graph-sources",
                "--graph",
                "payment.json",
                "--caller",
                "caller.rs",
                "--audit",
                "record",
                "--helper",
                "RESERVE=helpers/reserve.rs",
                "--helper",
                "MERCHANT=helpers/merchant.rs",
                "--helper",
                "SUM=helpers/sum.rs",
                "--helper",
                "CAP=helpers/cap.rs",
            ])
            .env("PATH", ""),
        2,
    );
    assert!(local["graph_audit"].is_null());
}

#[test]
fn missing_committed_sources_never_read_a_working_tree_replacement() {
    let (dir, base) = setup();
    let d = dir.path();
    fs::copy(d.join("helpers/cap.rs"), d.join("untracked")).unwrap();
    for name in ["untracked", "../untracked", "helpers/../untracked"] {
        let out = check(d, &base, "HEAD", name).output().unwrap();
        assert_eq!(out.status.code(), Some(2));
    }
    let missing = check(d, &base, "HEAD", "helpers/cap.rs")
        .env("PATH", "")
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(3));
    for extra in ["--repo", "--candidate", "--base"] {
        let out = Command::new(env!("CARGO_BIN_EXE_parallax"))
            .args([
                "check-graph-sources",
                "--graph",
                "absent",
                "--caller",
                "absent",
                "--helper",
                "CAP=absent",
                extra,
                "absent",
            ])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&out.stderr).contains("required"));
    }
}
