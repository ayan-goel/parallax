//! The selected base owns the graph policy, even when the proposal rewrites it.
use super::{commit, git, run};
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

const FILES: [&str; 4] = ["cap.json", "merchant.json", "reserve.json", "sum.json"];

fn setup() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/assembly");
    for file in FILES {
        fs::copy(source.join(file), dir.path().join(file)).unwrap();
    }
    let mut wiring: Value =
        serde_json::from_slice(&fs::read(source.join("wiring.json")).unwrap()).unwrap();
    // Two call sites share one CAP implementation. One is disconnected from the caller.
    let mut site = wiring["calls"][3].clone();
    site["name"] = json!("other_cap");
    wiring["calls"].as_array_mut().unwrap().push(site);
    fs::write(dir.path().join("wiring.json"), wiring.to_string()).unwrap();
    let base = commit(dir.path());
    (dir, base)
}

fn command(dir: &Path, base: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.arg("discover-revisions").arg("--repo").arg(dir).args([
        "--base",
        base,
        "--candidate",
        "HEAD",
        "--wiring",
        "wiring.json",
    ]);
    for file in FILES {
        cmd.args(["--module", file]);
    }
    cmd
}

fn renamed(dir: &Path, base: &str) -> Command {
    let mut cmd = command(dir, base);
    for file in [
        "reserve.json",
        "merchant.json",
        "sum.json",
        "cap renamed.json",
    ] {
        cmd.args(["--candidate-module", file]);
    }
    cmd
}

fn claims(graph: &Value) -> Vec<Value> {
    let mut claims = Vec::new();
    let mut record = |site: &Value, stage: &str, node: &Value| {
        for r in node["results"].as_array().unwrap() {
            claims.push(json!([
                site,
                stage,
                r["id"],
                r["revision"],
                r["approved"],
                r["outcome"]
            ]));
        }
    };
    for call in graph["calls"].as_array().unwrap() {
        for stage in ["callee", "precondition"] {
            record(&call["name"], stage, &call[stage]);
        }
    }
    record(&Value::Null, "caller", &graph["abstract_caller"]);
    claims
}

#[test]
fn pinned_wiring_and_exact_renames_preserve_every_fresh_outcome() {
    let (dir, base) = setup();
    let d = dir.path();
    git(d, &["mv", "cap.json", "cap renamed.json"]);
    fs::write(d.join("wiring.json"), "invalid candidate policy").unwrap();
    let candidate = commit(d);
    fs::write(d.join("merchant.json"), "dirty").unwrap();
    fs::write(d.join("cap.json"), "untracked").unwrap();
    let status = git(d, &["status", "--porcelain"]);
    let report = run(&mut renamed(d, &base), 0);
    assert_eq!(git(d, &["status", "--porcelain"]), status);
    assert_eq!(report["target"], "git_dependency_discovery");
    assert_eq!(report["release_authority"], false);
    assert_eq!(report["wiring"]["commit"], base);
    assert_eq!(report["base_modules"][0]["commit"], base);
    assert_eq!(report["candidate_modules"][3]["commit"], candidate);
    assert_eq!(report["candidate_modules"][3]["path"], "cap renamed.json");
    assert_eq!(
        report["candidate_modules"][3]["blob"],
        git(d, &["rev-parse", "HEAD:cap renamed.json"])
    );
    assert_eq!(
        report["candidate_modules"][3]["sha256"],
        report["base_modules"][0]["sha256"]
    );
    let discovery = &report["discovery"];
    assert_eq!(discovery["validated"].as_array().unwrap().len(), 5);
    assert_eq!(discovery["affected"], json!([]));
    assert_eq!(
        discovery["before"]["graph_sha256"],
        discovery["after"]["graph_sha256"]
    );
    let contract = &report["candidate_modules"][3]["contract"];
    assert_eq!(contract["id"], "CAP");
    assert_eq!(contract, &report["base_modules"][0]["contract"]);
    for site in discovery["after"]["calls"].as_array().unwrap() {
        if site["name"] == "capped" || site["name"] == "other_cap" {
            assert_eq!(site["contract_sha256"], contract["contract_sha256"]);
        }
    }
    let before = claims(&discovery["before"]);
    assert_eq!(before.len(), 12);
    assert!(before.iter().all(|c| c[4] == true && c[5] == "proven"));
    assert_eq!(before, claims(&discovery["after"]));
    // An untracked file cannot stand in for the missing committed path.
    let missing = run(&mut command(d, &base), 2);
    assert!(missing["discovery"].is_null());
    assert!(missing["diagnostic"].as_str().unwrap().contains("cap.json"));
}

#[test]
fn a_shared_fault_reaches_both_sites_and_all_consumers_despite_policy_substitution() {
    let (dir, base) = setup();
    let d = dir.path();
    let path = d.join("cap.json");
    let mut cap: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    cap["implementation"]["bindings"][0]["value"] = json!({"u64":0});
    fs::write(&path, cap.to_string()).unwrap();
    fs::write(d.join("wiring.json"), "{}").unwrap();
    commit(d);
    let report = run(&mut command(d, &base), 0);
    let result = &report["discovery"];
    assert_eq!(result["direct_changes"], json!(["capped", "other_cap"]));
    assert_eq!(
        result["affected"],
        json!(["capped", "combined", "merchant", "other_cap", "reserve"])
    );
    assert_eq!(result["before"]["decision"], "pass");
    assert_eq!(result["after"]["decision"], "fail");
    assert_eq!(result["after"]["blocked"].as_array().unwrap().len(), 2);
    for site in result["after"]["calls"].as_array().unwrap() {
        if site["name"] == "capped" || site["name"] == "other_cap" {
            assert_eq!(site["callee"]["results"][0]["outcome"], "refuted");
        }
    }
    cap["contract"]["ensures"] = json!({"bool":true});
    fs::write(&path, cap.to_string()).unwrap();
    commit(d);
    let stale = run(&mut command(d, &base), 2);
    assert!(stale["discovery"].is_null());
    assert!(stale["diagnostic"]
        .as_str()
        .unwrap()
        .contains("digest mismatch"));
}

#[test]
fn missing_modules_bad_paths_limits_and_execution_failures_stay_distinct() {
    let (dir, base) = setup();
    let d = dir.path();
    for arg in ["merchant.json", "../cap.json", "missing"] {
        let invalid = run(command(d, &base).args(["--candidate-module", arg]), 2);
        assert_eq!(invalid["full_check_required"], true);
        assert!(invalid["discovery"].is_null());
    }
    let mut many = command(d, &base);
    for _ in 0..17 {
        many.args(["--candidate-module", "cap.json"]);
    }
    assert!(run(many.env("PATH", ""), 2)["discovery"].is_null());
    assert!(run(command(d, &base).env("PATH", ""), 3)["discovery"].is_null());
    let stopped = run(command(d, &base).args(["--timeout-ms", "0"]), 2);
    assert_eq!(stopped["discovery"]["after"]["decision"], "incomplete");
    assert_eq!(stopped["full_check_required"], true);
}

fn caller() -> String {
    include_str!("../../../../examples/graph/caller.rs")
        .replace("let capped", "let other_cap = CAP(gross);\n    let capped")
}

#[test]
fn inspect_renamed_callers_at_immutable_commits_and_preserve_verified_graph_results() {
    let (dir, _) = setup();
    let d = dir.path();
    fs::write(d.join("caller.rs"), caller()).unwrap();
    let base = commit(d);
    git(d, &["mv", "caller.rs", "renamed caller.rs"]);
    let renamed = commit(d);
    let check = || {
        let mut cmd = command(d, &base);
        cmd.args([
            "--caller",
            "caller.rs",
            "--candidate-caller",
            "renamed caller.rs",
        ]);
        cmd
    };
    let good = run(&mut check(), 0);
    assert_eq!(good["version"], 2);
    assert_eq!(good["release_authority"], false);
    assert_eq!(good["full_check_required"], true);
    assert_eq!(good["base_caller"]["source"]["commit"], base);
    assert_eq!(good["candidate_caller"]["source"]["commit"], renamed);
    for (side, graph) in [("base_caller", "before"), ("candidate_caller", "after")] {
        assert_eq!(good[side]["inspection"]["matches"], true);
        assert_eq!(
            good[side]["source"]["sha256"],
            good[side]["inspection"]["source_sha256"]
        );
        assert_eq!(
            good[side]["inspection"]["graph_sha256"],
            good["discovery"][graph]["graph_sha256"]
        );
    }
    let edited = caller().replace("SUM(merchant, reserve)", "SUM(reserve, merchant)");
    fs::write(d.join("renamed caller.rs"), edited).unwrap();
    fs::write(d.join("wiring.json"), "ignored candidate wiring").unwrap();
    let change = commit(d);
    fs::write(d.join("renamed caller.rs"), caller()).unwrap();
    fs::write(d.join("caller.rs"), caller()).unwrap();
    let status = git(d, &["status", "--porcelain"]);
    let changed = run(&mut check(), 2);
    assert_eq!(changed["candidate_caller"]["source"]["commit"], change);
    assert_eq!(
        changed["candidate_caller"]["inspection"]["differences"][0]["kind"],
        "arguments"
    );
    assert_eq!(changed["discovery"]["after"]["decision"], "pass");
    assert_eq!(changed["discovery"]["affected"], json!([]));
    let missing = run(command(d, &base).args(["--caller", "caller.rs"]), 2);
    assert_eq!(missing["base_caller"]["inspection"]["matches"], true);
    assert!(missing["candidate_caller"]["inspection"].is_null());
    assert_eq!(missing["candidate_caller"]["exit_code"], 2);
    assert_eq!(git(d, &["status", "--porcelain"]), status);
}

#[test]
fn malformed_base_caller_or_bad_options_cannot_silently_disable_inspection() {
    let (dir, base) = setup();
    let d = dir.path();
    let conflict = command(d, &base)
        .args(["--candidate-caller", "x"])
        .env("PATH", "")
        .output()
        .unwrap();
    assert_eq!(conflict.status.code(), Some(2));
    assert!(conflict.stdout.is_empty());
    fs::write(d.join("caller.rs"), caller()).unwrap();
    commit(d);
    let result = run(command(d, &base).args(["--caller", "caller.rs"]), 2);
    assert_eq!(result["candidate_caller"]["inspection"]["matches"], true);
    assert_eq!(result["base_caller"]["exit_code"], 2);
    assert_eq!(result["discovery"]["before"]["decision"], "pass");
    let plain = run(&mut command(d, &base), 0);
    assert_eq!(plain["version"], 1);
    assert!(plain.get("base_caller").is_none());
}
