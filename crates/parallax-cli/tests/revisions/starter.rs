//! A syntactically valid draft remains unapproved even when the model passes.
use super::{commit, git, run, BASE};
use std::{fs, path::Path, process::Command};

fn init(d: &Path, base: &str, path: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.arg("init-check")
        .arg("--repo")
        .arg(d)
        .args(["--base", base, "--path", path, "--id", "sample"]);
    cmd
}

#[test]
fn draft_targets_round_trip_through_the_real_repository_checker_without_approval() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fallible");
    fs::write(d.join("fee.rs"), BASE).unwrap();
    for name in [
        "helpers.rs",
        "adjust.rs",
        "transfer.rs",
        "contract/original.rs",
        "contract/lib.rs",
    ] {
        let dst = d.join(name);
        fs::create_dir_all(dst.parent().unwrap()).unwrap();
        fs::copy(examples.join(name), dst).unwrap();
    }
    let base = commit(d);
    fs::write(d.join("fee.rs"), "unsupported dirty checkout").unwrap();
    let status = git(d, &["status", "--porcelain"]);
    let mut drafts = vec![];
    for (name, fields, n) in [
        ("fee.rs", 2, 1),
        ("helpers.rs", 4, 2),
        ("adjust.rs", 4, 2),
        ("transfer.rs", 6, 3),
        ("contract/original.rs", 6, 3),
    ] {
        let mut cmd = init(d, &base, name);
        if name.starts_with("contract/") {
            cmd.args(["--trait-file", "contract/lib.rs"]);
        }
        let draft = run(&mut cmd, 0);
        assert_eq!(draft["release_authority"], false);
        assert_eq!(draft["source"]["commit"], base);
        assert_eq!(draft["spec"]["outputs"].as_array().unwrap().len(), fields);
        let rules = draft["spec"]["requirements"].as_array().unwrap();
        assert_eq!(rules.len(), n);
        assert!(rules
            .iter()
            .all(|r| r["approved"] == false && r["required"] == true));
        drafts.push(draft);
    }
    assert_eq!(git(d, &["status", "--porcelain"]), status);
    assert_eq!(drafts[0]["spec"]["inputs"][1]["name"], "monthly_volume");
    for draft in drafts {
        let row = &draft["config"]["checks"][0];
        let out = d.join(row["spec"].as_str().unwrap());
        fs::create_dir_all(out.parent().unwrap()).unwrap();
        fs::write(out, serde_json::to_vec(&draft["spec"]).unwrap()).unwrap();
        fs::write(
            d.join(".parallax.json"),
            serde_json::to_vec(&draft["config"]).unwrap(),
        )
        .unwrap();
        fs::write(d.join("fee.rs"), BASE).unwrap();
        let id = commit(d);
        let doc = run(
            Command::new(env!("CARGO_BIN_EXE_parallax"))
                .arg("check-repo")
                .arg("--repo")
                .arg(d)
                .args(["--base", &id, "--candidate", &id, "--format", "json"]),
            2,
        );
        let pair = &doc["checks"][0]["report"]["comparison"];
        let proof = if row["kind"] == "function" {
            &pair["report"]
        } else {
            &pair["verification"]
        };
        assert_eq!(proof["decision"], "incomplete");
        assert!(proof["results"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["outcome"] == "proven" && r["approved"] == false));
    }
}

#[test]
fn no_partial_draft_for_an_unsupported_body_or_unknown_selector() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    fs::write(d.join("bad.rs"), "pub fn f(a:u64)->u64{a+1}").unwrap();
    fs::write(d.join("ok.rs"), BASE).unwrap();
    let base = commit(d);
    for path in ["bad.rs", "missing.rs"] {
        let doc = run(&mut init(d, &base, path), 2);
        assert!(doc["spec"].is_null() && doc["config"].is_null());
    }
    let doc = run(init(d, &base, "ok.rs").args(["--trait-file", "bad.rs"]), 2);
    assert!(doc["spec"].is_null());
    let doc = run(init(d, &base, "ok.rs").env("PATH", ""), 3);
    assert!(doc["spec"].is_null());
}

#[test]
fn invalid_id_cannot_select_an_output_path_and_no_tools_are_needed_beyond_git() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    fs::write(d.join("sample.rs"), BASE).unwrap();
    let base = commit(d);
    for id in ["../traversal", "two words", "", &"x".repeat(65)] {
        let doc = run(
            Command::new(env!("CARGO_BIN_EXE_parallax"))
                .arg("init-check")
                .arg("--repo")
                .arg(d)
                .args(["--path", "sample.rs", "--id", id]),
            2,
        );
        assert!(doc["config"].is_null());
    }
    #[cfg(unix)]
    {
        let tools = tempfile::tempdir().unwrap();
        let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|p| p.join("git"))
            .find(|p| p.is_file())
            .unwrap();
        std::os::unix::fs::symlink(git.canonicalize().unwrap(), tools.path().join("git")).unwrap();
        let doc = run(init(d, &base, "sample.rs").env("PATH", tools.path()), 0);
        assert_eq!(doc["source"]["commit"], base);
    }
}
