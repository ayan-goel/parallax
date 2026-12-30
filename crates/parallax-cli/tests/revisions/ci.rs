//! Exercise CI rendering against temporary repositories with real verifier outcomes.

use super::*;

fn ci(cmd: &mut Command, expected: i32) -> Value {
    let output = cmd.arg("--ci").output().unwrap();
    let raw = String::from_utf8(output.stdout).unwrap();
    assert!(!raw.contains("::") && !raw.contains("##["));
    let ci: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(output.status.code(), Some(expected));
    assert_eq!(ci["exit_code"], expected);
    assert_eq!(ci["version"], 1);
    assert_eq!(ci["target"], "git_revisions_ci");
    assert_eq!(ci["decision"], ci["report"]["decision"]);
    let summary = ci["summary_markdown"].as_str().unwrap();
    assert!(summary.contains(&format!(
        "{} (exit {expected})",
        ci["decision"].as_str().unwrap()
    )));
    if let Some(rows) = ci["report"]["comparison"]["results"].as_array() {
        for row in rows {
            assert!(summary.contains(&format!(
                "{} r{} {}",
                row["id"].as_str().unwrap(),
                row["revision"],
                row["outcome"].as_str().unwrap()
            )));
        }
    }
    ci
}

#[test]
fn ci_report_tracks_all_exit_codes_and_keeps_unmapped_issues_visible() {
    let (repo, base) = setup();
    let dir = repo.path();
    fs::write(dir.join("fee.rs"), GOOD).unwrap();
    commit(dir);
    let pass = ci(&mut revisions(dir, &base, "HEAD"), 0);
    assert_eq!(pass["annotations"], json!([]));
    assert!(pass["summary_markdown"]
        .as_str()
        .unwrap()
        .contains("Synthetic USD"));
    let incomplete = ci(revisions(dir, &base, "HEAD").args(["--timeout-ms", "0"]), 2);
    assert_eq!(incomplete["annotations"], json!([]));
    assert!(incomplete["summary_markdown"]
        .as_str()
        .unwrap()
        .contains("Open"));
    let error = ci(revisions(dir, &base, "HEAD").env("PATH", ""), 3);
    assert!(error["report"]["comparison"].is_null());
    assert!(error["replay_argv"].is_null());
    assert_eq!(error["annotations"], json!([]));

    fs::write(
        dir.join("fee.rs"),
        include_bytes!("../../../../examples/fees/unsupported.rs"),
    )
    .unwrap();
    let candidate = commit(dir);
    let rejected = ci(&mut revisions(dir, &base, "HEAD"), 2);
    let annotations = rejected["annotations"].as_array().unwrap();
    assert_eq!(annotations.len(), 1);
    assert_eq!(annotations[0]["commit"], candidate);
    assert_eq!(annotations[0]["line"], 3);
    assert_eq!(annotations[0]["level"], "warning");
    assert_eq!(
        rejected["report"]["comparison"]["results"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
}

#[test]
fn ci_annotations_are_unique_and_replay_pins_a_fault_despite_policy_and_ref_changes() {
    let (repo, base) = setup();
    let dir = repo.path();
    let name = "new,fee%0A.rs";
    fs::write(dir.join(name), REGRESSION).unwrap();
    fs::write(
        dir.join("policy.json"),
        include_bytes!("../../../../examples/fees/weakened.json"),
    )
    .unwrap();
    let candidate = commit(dir);
    let run_ci = || {
        ci(
            revisions(dir, &base, "HEAD").args(["--candidate-path", name]),
            1,
        )
    };
    let report = run_ci();
    assert_eq!(report["annotations"], run_ci()["annotations"]);
    let rows = report["annotations"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["commit"], candidate);
    assert_eq!(rows[0]["path"], name);
    assert_eq!(rows[0]["line"], 1);
    assert_eq!(rows[0]["level"], "error");
    let command = rows[0]["command"].as_str().unwrap();
    assert!(command.contains("file=new%2Cfee%250A.rs"));
    assert!(command.contains("FEE-01"));
    assert!(!command.contains('\n'));
    let summary = report["summary_markdown"].as_str().unwrap();
    assert!(summary.contains("100000000") && summary.contains("Witness"));
    assert!(summary.contains(&base) && summary.contains(&candidate));
    fs::write(dir.join(name), GOOD).unwrap();
    commit(dir);
    let argv = report["replay_argv"].as_array().unwrap();
    let replay = run(
        Command::new(env!("CARGO_BIN_EXE_parallax"))
            .current_dir(dir)
            .args(argv.iter().skip(1).map(|a| a.as_str().unwrap())),
        1,
    );
    assert_eq!(replay["candidate"]["commit"], candidate);
    assert_eq!(replay["spec"]["commit"], base);
}

#[test]
fn ci_quotes_hostile_markdown_and_suppresses_unsafe_location_commands() {
    let (repo, _) = setup();
    let dir = repo.path();
    let mut policy: Value = serde_json::from_slice(SPEC).unwrap();
    policy["scope"] = json!("notes\n\n##[warning]injected\r::error::bad\n```<img src=x>\u{202e}");
    fs::write(dir.join("policy.json"), policy.to_string()).unwrap();
    let base = commit(dir);
    let name = "##[error]$(echo unsafe).rs";
    fs::write(dir.join(name), REGRESSION).unwrap();
    commit(dir);
    let report = ci(
        revisions(dir, &base, "HEAD").args(["--candidate-path", name]),
        1,
    );
    assert_eq!(report["annotations"], json!([]));
    let md = report["summary_markdown"].as_str().unwrap();
    for token in ["##[", "::error::", "<img", "```", "\r", "\u{202e}"] {
        assert!(!md.contains(token), "{token:?}");
    }
    assert!(md.contains("FEE-01 r1 refuted"));
    assert_eq!(report["report"]["candidate"]["path"], name);
}

#[test]
fn ci_reads_a_fork_commit_without_checkout_or_remote_credentials() {
    let (repo, base) = setup();
    let dir = repo.path();
    let fork = tempfile::tempdir().unwrap();
    git(
        dir,
        &[
            "clone",
            "-q",
            "--no-hardlinks",
            ".",
            fork.path().to_str().unwrap(),
        ],
    );
    fs::write(fork.path().join("fee.rs"), REGRESSION).unwrap();
    fs::write(fork.path().join("policy.json"), b"untrusted policy").unwrap();
    let candidate = commit(fork.path());
    git(
        dir,
        &[
            "fetch",
            "-q",
            "--no-tags",
            "--no-write-fetch-head",
            fork.path().to_str().unwrap(),
            &candidate,
        ],
    );
    let report = ci(
        revisions(dir, &base, &candidate)
            .env_remove("GH_TOKEN")
            .env_remove("GITHUB_TOKEN"),
        1,
    );
    assert_eq!(report["annotations"][0]["commit"], candidate);
    assert_eq!(report["report"]["spec"]["commit"], base);
    assert_eq!(git(dir, &["rev-parse", "HEAD"]), base);
    assert_eq!(fs::read(dir.join("fee.rs")).unwrap(), BASE);
}

#[test]
fn base_only_violations_never_point_to_candidate_code() {
    let (repo, _) = setup();
    let dir = repo.path();
    let mut policy: Value = serde_json::from_slice(SPEC).unwrap();
    policy["requirements"]
        .as_array_mut()
        .unwrap()
        .retain(|r| r["id"] == "FEE-03");
    fs::write(dir.join("policy.json"), policy.to_string()).unwrap();
    let broken_base = std::str::from_utf8(BASE).unwrap().replace("* 290", "* 280");
    fs::write(dir.join("fee.rs"), broken_base).unwrap();
    let base = commit(dir);
    fs::write(dir.join("fee.rs"), GOOD).unwrap();
    let candidate = commit(dir);
    let report = ci(&mut revisions(dir, &base, &candidate), 1);
    assert_eq!(report["annotations"], json!([]));
    assert!(report["summary_markdown"]
        .as_str()
        .unwrap()
        .contains("FEE-03 r1 refuted"));
}
