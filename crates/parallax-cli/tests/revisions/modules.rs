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
