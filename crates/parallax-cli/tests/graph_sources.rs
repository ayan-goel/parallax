//! The complete source selection must account for every declared contract and
//! every site, even when the model passes or several calls share a function.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

const GRAPH: &str = include_str!("../../../examples/graph/payment.json");
const CALLER: &str = include_str!("../../../examples/graph/caller.rs");
const CAP: &str = include_str!("../../../examples/graph/helpers/cap.rs");

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, bytes) in [
        ("graph", GRAPH),
        ("caller", CALLER),
        ("cap", CAP),
        (
            "merchant",
            include_str!("../../../examples/graph/helpers/merchant.rs"),
        ),
        (
            "reserve",
            include_str!("../../../examples/graph/helpers/reserve.rs"),
        ),
        (
            "sum",
            include_str!("../../../examples/graph/helpers/sum.rs"),
        ),
    ] {
        fs::write(dir.path().join(name), bytes).unwrap();
    }
    dir
}

fn select(d: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(d).args([
        "check-graph-sources",
        "--graph",
        "graph",
        "--caller",
        "caller",
        "--helper",
        "RESERVE=reserve",
        "--helper",
        "SUM=sum",
        "--helper",
        "MERCHANT=merchant",
    ]);
    cmd
}

fn complete(d: &Path) -> Command {
    let mut cmd = select(d);
    cmd.args(["--helper", "CAP=cap"]);
    cmd
}

fn run(cmd: &mut Command, code: i32) -> Value {
    let out = cmd.output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(code),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["target"], "rust_graph_sources");
    assert_eq!(report["version"], 1);
    assert_eq!(report["release_authority"], false);
    assert_eq!(report["caller_executed"], false);
    assert_eq!(report["exit_code"], code);
    report
}

#[test]
fn all_sites_match_direct_checks_even_with_a_shared_definition() {
    let dir = fixture();
    let d = dir.path();
    let mut graph: Value = serde_json::from_str(GRAPH).unwrap();
    let mut other = graph["calls"][3].clone();
    other["name"] = json!("again");
    other["arguments"] = json!(["capped"]);
    graph["calls"].as_array_mut().unwrap().push(other);
    graph["calls"][2]["arguments"] = json!(["again"]);
    fs::write(d.join("graph"), graph.to_string()).unwrap();
    let source = CALLER.replace(
        "let merchant = MERCHANT(capped);",
        "let again = CAP(capped); let merchant = MERCHANT(again);",
    );
    fs::write(d.join("caller"), source).unwrap();
    let result = run(&mut complete(d), 0);
    assert_eq!(result["caller"]["matches"], true);
    assert_eq!(result["graph"]["decision"], "pass");
    assert_eq!(result["graph"]["calls"].as_array().unwrap().len(), 5);
    assert_eq!(result["helpers"].as_object().unwrap().len(), 4);
    assert_eq!(
        result["helpers"]["CAP"]["sites"],
        json!(["again", "capped"])
    );
    for row in result["graph"]["calls"].as_array().unwrap() {
        let id = row["callee"]["results"][0]["id"].as_str().unwrap();
        let helper = &result["helpers"][id];
        assert!(helper["sites"].as_array().unwrap().contains(&row["name"]));
        let check = &helper["check"];
        for key in ["contract_sha256", "implementation_sha256"] {
            assert!(check[key].is_string());
            assert_eq!(check[key], row[key]);
        }
        assert_eq!(
            check["report"]["results"][0]["outcome"],
            row["callee"]["results"][0]["outcome"]
        );
        assert_eq!(check["report"]["results"][1]["outcome"], "proven");
        assert_eq!(check["graph_sha256"], result["graph"]["graph_sha256"]);
    }
}

#[test]
fn a_passing_graph_cannot_hide_a_wrong_caller_or_faulty_body() {
    let dir = fixture();
    let d = dir.path();
    fs::write(
        d.join("caller"),
        CALLER.replace("merchant, reserve", "reserve, merchant"),
    )
    .unwrap();
    let mismatch = run(&mut complete(d), 2);
    assert_eq!(mismatch["caller"]["differences"][0]["kind"], "arguments");
    assert_eq!(mismatch["graph"]["decision"], "pass");
    assert_eq!(mismatch["helpers"]["SUM"]["check"]["exit_code"], 0);
    fs::write(d.join("cap"), CAP.replace("{ 10_000 }", "{ 9_999 }")).unwrap();
    let fault = run(&mut complete(d), 1);
    assert_eq!(fault["caller"]["matches"], false);
    assert_eq!(fault["graph"]["decision"], "pass");
    assert_eq!(
        fault["helpers"]["CAP"]["check"]["observations"][2]["compiled"],
        "9999"
    );
    assert_eq!(fault["helpers"]["SUM"]["check"]["exit_code"], 0);
}

#[test]
fn a_broken_model_preserves_blocked_claims_even_when_the_rust_matches() {
    let dir = fixture();
    let d = dir.path();
    let mut graph: Value = serde_json::from_str(GRAPH).unwrap();
    graph["calls"][3]["implementation"]["bindings"][0]["value"] = json!({"u64":0});
    fs::write(d.join("graph"), graph.to_string()).unwrap();
    fs::write(d.join("cap"), "pub fn CAP(_amount:u64)->u64 { 0 }").unwrap();
    let result = run(&mut complete(d), 1);
    assert_eq!(result["graph"]["decision"], "fail");
    assert_eq!(result["graph"]["blocked"].as_array().unwrap().len(), 2);
    let rows = &result["helpers"]["CAP"]["check"]["report"]["results"];
    assert_eq!(rows[0]["outcome"], "refuted");
    assert_eq!(rows[1]["outcome"], "proven");
}

#[test]
fn reject_missing_extra_or_duplicate_mappings_before_helper_access() {
    let dir = fixture();
    let d = dir.path();
    for extra in [
        &[][..],
        &["--helper", "OTHER=absent"],
        &["--helper", "CAP=absent", "--helper", "CAP=cap"],
        &["--helper", "CAP="],
    ] {
        let out = select(d).args(extra).env("PATH", "").output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{out:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("helper"));
    }
    let missing = select(d)
        .args(["--helper", "CAP=missing"])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(3));
}

#[test]
fn unfinished_checks_and_infrastructure_errors_remain_distinct() {
    let dir = fixture();
    let d = dir.path();
    let empty = run(complete(d).args(["--timeout-ms", "0"]), 2);
    assert_eq!(empty["graph"]["decision"], "incomplete");
    assert_eq!(empty["helpers"]["CAP"]["check"]["exit_code"], 2);
    let failed = run(complete(d).env("PATH", ""), 3);
    assert_eq!(failed["graph"]["decision"], "error");
    assert_eq!(failed["helpers"].as_object().unwrap().len(), 4);
}

#[test]
fn keep_the_abstract_counterexample_and_the_exact_caller_decision() {
    let dir = fixture();
    let d = dir.path();
    let mut graph: Value = serde_json::from_str(GRAPH).unwrap();
    graph["calls"][0]["contract"]["ensures"] = json!({"bool":true});
    fs::write(d.join("graph"), graph.to_string()).unwrap();
    let result = run(&mut complete(d), 0);
    assert_eq!(result["graph"]["abstract_caller"]["decision"], "fail");
    assert_eq!(result["graph"]["concrete_caller"]["decision"], "pass");
    assert_eq!(result["helpers"]["SUM"]["check"]["exit_code"], 0);
    graph["requirements"][1]["assert"] = json!({"eq":[{"ref":"disbursed"},{"u64":0}]});
    fs::write(d.join("graph"), graph.to_string()).unwrap();
    let result = run(&mut complete(d), 1);
    assert_eq!(result["graph"]["concrete_caller"]["decision"], "fail");
    assert!(result["helpers"]
        .as_object()
        .unwrap()
        .values()
        .all(|h| h["check"]["exit_code"] == 0));
}

#[test]
fn swapped_files_and_pending_approval_cannot_count_as_correspondence() {
    let dir = fixture();
    let d = dir.path();
    let missing = run(select(d).args(["--helper", "CAP=merchant"]), 2);
    assert_eq!(missing["graph"]["decision"], "pass");
    assert!(missing["helpers"]["CAP"]["check"]["report"].is_null());
    assert_eq!(missing["helpers"]["MERCHANT"]["check"]["exit_code"], 0);
    let mut graph: Value = serde_json::from_str(GRAPH).unwrap();
    graph["calls"][2]["contract"]["approved"] = json!(false);
    fs::write(d.join("graph"), graph.to_string()).unwrap();
    let pending = run(&mut complete(d), 2);
    assert_eq!(pending["graph"]["decision"], "incomplete");
    assert_eq!(pending["helpers"]["MERCHANT"]["check"]["exit_code"], 2);
}

#[path = "graph_sources/replay.rs"]
mod replay;
