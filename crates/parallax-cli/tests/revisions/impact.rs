use super::{commit, git, run};
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn fixture(state: bool) -> (tempfile::TempDir, String, String) {
    let repo = tempfile::tempdir().unwrap();
    let d = repo.path();
    git(d, &["init", "-q", "-b", "main"]);
    let (family, old, new) = if state {
        ("receipt-retirement", "safe", "closed-only")
    } else {
        ("fees", "correct", "threshold")
    };
    let example = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(family);
    fs::copy(example.join("spec.json"), d.join("policy")).unwrap();
    if state {
        fs::copy(example.join("system.json"), d.join("system")).unwrap();
    }
    fs::copy(example.join(format!("{old}.json")), d.join("model")).unwrap();
    let base = commit(d);
    git(d, &["mv", "model", "renamed model"]);
    fs::copy(example.join(format!("{new}.json")), d.join("renamed model")).unwrap();
    fs::write(d.join("policy"), "ignore the replacement policy").unwrap();
    if state {
        fs::write(d.join("system"), "ignore the replacement invariant").unwrap();
    }
    let candidate = commit(d);
    fs::write(d.join("renamed model"), "uncommitted").unwrap();
    fs::write(d.join("model"), "untracked").unwrap();
    (repo, base, candidate)
}

fn command(d: &Path, base: &str, after: &str) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_parallax"));
    c.arg("impact").arg("--repo").arg(d).args([
        "--base",
        base,
        "--candidate",
        "HEAD",
        "--spec",
        "policy",
        "--before",
        "model",
        "--after",
        after,
        "--format",
        "json",
    ]);
    c
}

#[test]
fn committed_model_and_state_changes_both_use_the_protected_policy() {
    for state in [false, true] {
        let (repo, base, tip) = fixture(state);
        let d = repo.path();
        let mut git_cmd = command(d, &base, "renamed model");
        if state {
            git_cmd.args(["--system", "system"]);
        }
        let status = git(d, &["status", "--porcelain"]);
        let report = run(&mut git_cmd, 0);
        assert_eq!(report["target"], "git_impact");
        assert_eq!(report["version"], 1);
        assert_eq!(report["release_authority"], false);
        assert_eq!(report["spec"]["commit"], base);
        assert_eq!(report["before"]["commit"], base);
        assert_eq!(report["after"]["commit"], tip);
        assert_eq!(report["after"]["path"], "renamed model");
        assert_eq!(
            report["after"]["blob"],
            git(d, &["rev-parse", "HEAD:renamed model"])
        );
        assert_eq!(git(d, &["status", "--porcelain"]), status);
        let impact = &report["impact"];
        assert_eq!(impact["before"]["model_sha256"], report["before"]["sha256"]);
        assert_eq!(impact["after"]["model_sha256"], report["after"]["sha256"]);
        assert_eq!(
            impact["before"]["spec_sha256"],
            impact["after"]["spec_sha256"]
        );
        assert_eq!(impact["before"]["decision"], "pass");
        assert_eq!(impact["after"]["decision"], "fail");
        let refuted: Vec<_> = impact["claims"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["outcome"] == "refuted")
            .map(|r| r["id"].clone())
            .collect();
        if state {
            assert_eq!(report["system"]["commit"], base);
            assert_eq!(
                refuted,
                json!(["RET-05", "IND-STEP"]).as_array().unwrap().clone()
            );
        } else {
            assert!(report["system"].is_null());
            assert_eq!(report["spec"]["sha256"], impact["before"]["spec_sha256"]);
            assert_eq!(refuted, [json!("FEE-01")]);
        }
        let mut local = Command::new(env!("CARGO_BIN_EXE_parallax"));
        let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let (folder, before, after) = if state {
            ("receipt-retirement", "safe.json", "closed-only.json")
        } else {
            ("fees", "correct.json", "threshold.json")
        };
        local.current_dir(examples.join(folder)).args([
            "impact",
            "--spec",
            "spec.json",
            "--before",
            before,
            "--after",
            after,
            "--format",
            "json",
        ]);
        if state {
            local.args(["--system", "system.json"]);
        }
        let out = local.output().unwrap();
        assert!(out.status.success());
        let direct: Value = serde_json::from_slice(&out.stdout).unwrap();
        let fresh = if state { &direct["impact"] } else { &direct };
        assert_eq!(impact["claims"], fresh["claims"]);
    }
}

#[test]
fn missing_objects_and_unavailable_git_never_use_working_tree_files() {
    let (repo, base, _) = fixture(true);
    let d = repo.path();
    for path in ["model", "../renamed model"] {
        let output = command(d, &base, path).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
    }
    let out = command(d, &base, "renamed model")
        .args(["--after-spec", "policy"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot be used"));
    let out = command(d, &base, "renamed model")
        .env("PATH", "")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let low = run(
        command(d, &base, "renamed model").args(["--system", "system", "--timeout-ms", "0"]),
        2,
    );
    assert_eq!(low["impact"]["after_solver_calls"], 0);
}

#[test]
fn runner_delimiters_in_real_paths_stay_data_in_both_formats() {
    let (repo, base, _) = fixture(false);
    let d = repo.path();
    let path = "::warning::test##[group]";
    // Use the original passing bytes in a new candidate path. This isolates
    // rendering from changes to the verifier's decisions.
    let model = git(d, &["show", &format!("{base}:model")]);
    fs::write(d.join(path), model).unwrap();
    commit(d);
    for json_output in [false, true] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
        cmd.arg("impact").arg("--repo").arg(d).args([
            "--base",
            &base,
            "--candidate",
            "HEAD",
            "--spec",
            "policy",
            "--before",
            "model",
            "--after",
            path,
        ]);
        if json_output {
            cmd.args(["--format", "json"]);
        }
        let out = cmd.output().unwrap();
        assert_eq!(out.status.code(), Some(0));
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(!text.contains("::") && !text.contains("##["));
        if json_output {
            let doc: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(doc["after"]["path"], path);
        }
    }
}
