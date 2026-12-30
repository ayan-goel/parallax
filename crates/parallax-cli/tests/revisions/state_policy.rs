//! All four files must come from independently selected Git objects.
use super::{commit, git, run};
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

const SPEC: &str = include_str!("../../../../examples/refunds/spec.json");
const SYSTEM: &str = include_str!("../../../../examples/refunds/system.json");

fn setup() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    fs::write(d.join("spec"), SPEC).unwrap();
    fs::write(d.join("system"), SYSTEM).unwrap();
    let base = commit(d);
    (dir, base)
}

fn cmd(d: &Path, base: &str, candidate: &str, system: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.arg("review-spec").arg("--repo").arg(d).args([
        "--base",
        base,
        "--candidate",
        candidate,
        "--baseline-spec",
        "spec",
        "--spec",
        "spec",
        "--baseline-system",
        "system",
        "--system",
        system,
        "--format",
        "json",
    ]);
    cmd
}

#[test]
fn changed_invariant_at_a_renamed_path_is_bound_through_replay() {
    let (dir, base) = setup();
    let d = dir.path();
    let path = "new system::warning::foo";
    git(d, &["mv", "system", path]);
    let mut system: Value = serde_json::from_str(SYSTEM).unwrap();
    system["invariant"] = json!({"bool":true});
    fs::write(d.join(path), system.to_string()).unwrap();
    let candidate = commit(d);
    fs::write(d.join(path), SYSTEM).unwrap();
    fs::write(d.join("spec"), "dirty").unwrap();
    let status = git(d, &["status", "--porcelain"]);
    let output = cmd(d, &base, "HEAD", path).output().unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(!text.contains("::warning::"));
    let mut doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["target"], "git_state_review");
    assert_eq!(doc["release_authority"], false);
    assert_eq!(doc["review"]["system_changes"], json!(["invariant"]));
    assert_eq!(doc["review"]["approval_retained"], false);
    assert_eq!(doc["candidate"]["system"]["path"], path);
    for (side, version, id) in [
        ("base", "before", &base),
        ("candidate", "after", &candidate),
    ] {
        for file in ["spec", "system"] {
            let obj = &doc[side][file];
            assert_eq!(obj["commit"], *id);
            assert_eq!(
                obj["sha256"],
                doc["review"][version][format!("{file}_sha256")]
            );
            assert_eq!(
                obj["blob"],
                git(
                    d,
                    &[
                        "rev-parse",
                        &format!("{id}:{}", obj["path"].as_str().unwrap())
                    ]
                )
            );
        }
    }
    assert_eq!(git(d, &["status", "--porcelain"]), status);
    let saved = d.join("saved");
    fs::write(&saved, text).unwrap();
    // Advance HEAD without staging the deliberately invalid working tree.
    git(d, &["commit", "--allow-empty", "-qm", "move the branch"]);
    let result = run(
        cmd(d, &base, &candidate, path).arg("--audit").arg(&saved),
        0,
    );
    assert_eq!(result["target"], "git_state_review_replay");
    assert_eq!(result["review"]["saved_exit_code"], 2);
    assert_eq!(result["review"]["review"]["queries_replayed"], 6);
    run(cmd(d, &base, "HEAD", path).arg("--audit").arg(&saved), 2);
    doc["candidate"]["system"]["blob"] = json!("other");
    fs::write(&saved, doc.to_string()).unwrap();
    run(
        cmd(d, &base, &candidate, path).arg("--audit").arg(&saved),
        2,
    );
}

#[test]
fn no_local_substitutions_for_missing_symlinked_or_identical_content() {
    let (dir, base) = setup();
    let d = dir.path();
    fs::copy(d.join("system"), d.join("copy")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("system", d.join("link")).unwrap();
    let candidate = commit(d);
    fs::write(d.join("untracked"), SYSTEM).unwrap();
    let same = run(&mut cmd(d, &base, "HEAD", "system"), 0);
    assert_eq!(same["review"]["approval_retained"], true);
    let saved = d.join("saved");
    fs::write(&saved, same.to_string()).unwrap();
    run(
        cmd(d, &base, &candidate, "copy").arg("--audit").arg(&saved),
        2,
    );
    for path in ["untracked", "link", "../system"] {
        let out = cmd(d, &base, &candidate, path).output().unwrap();
        assert_eq!(out.status.code(), Some(2));
    }
    assert_eq!(
        cmd(d, &base, &candidate, "system")
            .env("PATH", "")
            .output()
            .unwrap()
            .status
            .code(),
        Some(3)
    );
}

#[test]
fn business_only_change_is_visible_even_when_system_blobs_are_identical() {
    let (dir, base) = setup();
    let d = dir.path();
    let mut spec: Value = serde_json::from_str(SPEC).unwrap();
    spec["requirements"].as_array_mut().unwrap().remove(4);
    fs::write(d.join("spec"), spec.to_string()).unwrap();
    let candidate = commit(d);
    let result = run(&mut cmd(d, &base, &candidate, "system"), 2);
    assert_eq!(result["review"]["system_changes"], json!([]));
    assert_eq!(result["review"]["approval_retained"], false);
    assert!(result["review"]["review"]["claims"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["id"] == "REF-05" && r["changes"] == json!(["deleted"])));
}
