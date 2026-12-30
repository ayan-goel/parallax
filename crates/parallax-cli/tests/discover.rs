use serde_json::{json, Value};
use std::{path::Path, process::Command};

const GRAPH: &str = include_str!("../../../examples/graph/payment.json");
const LABELS: &str = include_str!("../../../examples/graph/expected.json");

fn run(before: &Value, after: &Value, labels: Option<Value>, exit: i32) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str, data: &Value| {
        let p = dir.path().join(name);
        std::fs::write(&p, serde_json::to_vec(data).unwrap()).unwrap();
        p
    };
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")))
        .arg("discover")
        .arg("--before")
        .arg(file("before", before))
        .arg("--after")
        .arg(file("after", after));
    if let Some(labels) = labels {
        cmd.arg("--expected").arg(file("expected", &labels));
    }
    let out = cmd.output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(exit),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["release_authority"], false);
    assert_eq!(report["exit_code"], exit);
    report
}

#[test]
fn permutation_keeps_the_same_diamond() {
    let old: Value = serde_json::from_str(GRAPH).unwrap();
    let mut new = old.clone();
    new["calls"].as_array_mut().unwrap().reverse();
    let r = run(&old, &new, Some(serde_json::from_str(LABELS).unwrap()), 0);
    assert_eq!(r["affected"], json!([]));
    assert_eq!(r["validated"].as_array().unwrap().len(), 4);
    assert_eq!(r["after"]["decision"], "pass");
}

#[test]
fn changed_leaf_propagates_through_chain_and_diamond_but_not_a_disconnected_site() {
    let mut old: Value = serde_json::from_str(GRAPH).unwrap();
    let mut isolated = old["calls"][3].clone();
    isolated["name"] = json!("unused");
    isolated["contract"]["id"] = json!("UNUSED");
    old["calls"].as_array_mut().unwrap().push(isolated);
    let mut first = old["calls"][3].clone();
    first["name"] = json!("source");
    first["contract"]["id"] = json!("SOURCE");
    old["calls"].as_array_mut().unwrap().push(first);
    old["calls"][3]["arguments"][0] = json!("source");
    let mut new = old.clone();
    new["calls"][5]["implementation"]["bindings"][0]["value"] = json!({"u64":0});
    let mut labels: Value = serde_json::from_str(LABELS).unwrap();
    labels["edges"]
        .as_array_mut()
        .unwrap()
        .push(json!(["source", "capped"]));
    labels["affected"] = json!(["source", "capped", "merchant", "reserve", "combined"]);
    let r = run(&old, &new, Some(labels), 0);
    assert_eq!(r["validated"], json!(["unused"]));
    assert_eq!(r["after"]["decision"], "fail");
    assert_eq!(r["after"]["blocked"].as_array().unwrap().len(), 2);
    assert_eq!(r["after"]["calls"].as_array().unwrap().len(), 6);
}

#[test]
fn unknown_sources_and_wrong_labels_block_selection() {
    let old: Value = serde_json::from_str(GRAPH).unwrap();
    let mut new = old.clone();
    new["calls"][0]["arguments"][0] = json!("missing");
    let r = run(&old, &new, None, 2);
    assert!(r["after"].is_null());
    assert!(r["full_check_required"].as_bool().unwrap());
    assert_eq!(r["before"]["decision"], "pass");
    let r = run(
        &old,
        &old,
        Some(json!({"version":1,"edges":[["reserve","merchant"]],"affected":["combined"]})),
        2,
    );
    assert_eq!(r["extra_edges"].as_array().unwrap().len(), 4);
    assert_eq!(r["missing_edges"], json!([["reserve", "merchant"]]));
    assert_eq!(r["missing_affected"], json!(["combined"]));
    assert_eq!(r["after"]["decision"], "pass");
    assert_eq!(r["full_check_required"], true);
}

#[test]
fn dropping_an_unused_site_records_removal_without_predicting_its_reuse() {
    let new: Value = serde_json::from_str(GRAPH).unwrap();
    let mut old = new.clone();
    let mut unused = old["calls"][3].clone();
    unused["name"] = json!("unused");
    old["calls"].as_array_mut().unwrap().push(unused);
    let r = run(&old, &new, Some(serde_json::from_str(LABELS).unwrap()), 0);
    assert_eq!(r["removed_calls"], json!(["unused"]));
    assert_eq!(r["validated"].as_array().unwrap().len(), 4);
}

#[test]
fn caller_edits_are_checked_even_when_all_sites_are_unchanged() {
    let old: Value = serde_json::from_str(GRAPH).unwrap();
    let mut new = old.clone();
    new["bindings"][0]["value"] = json!({"u64":0});
    let r = run(&old, &new, None, 0);
    assert_eq!(r["affected"], json!([]));
    assert_eq!(r["after"]["decision"], "fail");
    assert_eq!(
        r["after"]["concrete_caller"]["results"][0]["outcome"],
        "refuted"
    );
}
