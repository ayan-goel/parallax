//! Differential checks on both sides of the graph's abstraction boundary.
use parallax_engine::{
    composition::graph::{check, GraphReport},
    policy::{Decision, Outcome},
    verify::CacheOptions,
};
use serde_json::{json, Value};
use std::path::Path;

const PAYMENT: &[u8] = include_bytes!("../../../examples/graph/payment.json");

async fn run(dir: &Path, data: &[u8], fresh: bool) -> GraphReport {
    let report = check(data, 5000, Some(CacheOptions { dir, fresh }), false)
        .await
        .unwrap();
    for call in &report.calls {
        for stage in [&call.callee, &call.precondition] {
            assert!(stage.cache.is_none());
            assert_eq!(stage.results.len(), 1);
            assert_eq!(stage.results[0].queries.len(), 2);
        }
    }
    report
}

async fn compare(dir: &Path, candidate: Value, reuse: bool) -> String {
    let bytes = serde_json::to_vec(&candidate).unwrap();
    let cached = run(dir, &bytes, false).await;
    let fresh = run(dir, &bytes, true).await;
    assert_eq!(cached.decision, Decision::Pass);
    assert_eq!(fresh.decision, cached.decision);
    assert_eq!(fresh.contracts_sha256, cached.contracts_sha256);
    let a = cached.abstract_caller.unwrap();
    let b = fresh.abstract_caller.unwrap();
    assert_eq!(a.results.len(), 2);
    assert_eq!(b.results.len(), 2);
    for (left, right) in a.results.iter().zip(&b.results) {
        assert_eq!(left.requirement.id, right.requirement.id);
        assert_eq!(left.outcome, Outcome::Proven);
        assert_eq!(left.outcome, right.outcome);
        let old = left.cache.as_ref().unwrap();
        let new = right.cache.as_ref().unwrap();
        assert_eq!(old.key, new.key);
        assert_eq!(old.reused, reuse);
        assert_eq!(old.solver_calls, if reuse { 0 } else { 2 });
        assert!(!new.reused);
        assert_eq!(new.solver_calls, 2);
    }
    cached.contracts_sha256
}

#[tokio::test]
async fn reuse_after_equivalent_rewrite_but_block_a_broken_body() {
    let root = tempfile::tempdir().unwrap();
    let dir = &root.path().join("cache");
    let seed = run(dir, PAYMENT, false).await;
    assert_eq!(seed.decision, Decision::Pass);
    let mut rewrite: Value = serde_json::from_slice(PAYMENT).unwrap();
    // Use the same private name in multiple helper bodies. Each must be
    // isolated both during its standalone check and in the SUM site.
    for index in [1, 2] {
        let bindings = &mut rewrite["calls"][index]["implementation"]["bindings"];
        let result = bindings[0]["name"].clone();
        let expr = bindings[0]["value"].clone();
        *bindings = json!([
            {"name":"local","value":expr},
            {"name":result,"value":{"add":[{"ref":"local"},{"u64":0}]}}
        ]);
    }
    rewrite["calls"].as_array_mut().unwrap().reverse();
    assert_eq!(
        compare(dir, rewrite.clone(), true).await,
        seed.contracts_sha256
    );
    rewrite["calls"][1]["implementation"]["bindings"][1]["value"] = json!({"u64":0});
    let bad = serde_json::to_vec(&rewrite).unwrap();
    for fresh in [false, true] {
        let blocked = run(dir, &bad, fresh).await;
        assert_eq!(blocked.decision, Decision::Fail);
        assert_eq!(blocked.contracts_sha256, seed.contracts_sha256);
        assert_eq!(blocked.calls[1].callee.decision, Decision::Fail);
        assert!(blocked.abstract_caller.is_none());
        assert_eq!(blocked.blocked.len(), 2);
    }
}

#[tokio::test]
async fn equivalent_contract_edits_and_rewiring_require_new_proofs() {
    let root = tempfile::tempdir().unwrap();
    let dir = &root.path().join("cache");
    let seed = run(dir, PAYMENT, false).await;
    assert_eq!(seed.decision, Decision::Pass);
    let graph: Value = serde_json::from_slice(PAYMENT).unwrap();
    // Simulate independently reviewed revisions in memory. Even equivalent
    // formulas or a commutative change of arguments cannot retain old keys.
    for path in [
        "/calls/3/contract/requires",
        "/calls/3/contract/ensures",
        "/calls/0/arguments",
    ] {
        let mut candidate = graph.clone();
        let original = graph.pointer(path).unwrap();
        *candidate.pointer_mut(path).unwrap() = if original.is_array() {
            json!(["reserve", "merchant"])
        } else {
            json!({"and":[original,{"bool":true}]})
        };
        assert_ne!(compare(dir, candidate, false).await, seed.contracts_sha256);
    }
}
