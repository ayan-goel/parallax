//! A warm proof must never mask a change in the abstract return domain.

use parallax_engine::{
    composition::graph::{check, GraphReport},
    policy::{Decision, Outcome},
    verify::{CacheOptions, Report},
};
use serde_json::{json, Value};
use std::path::Path;

const PAYMENT: &[u8] = include_bytes!("../../../examples/graph/payment.json");

fn same_claims(cached: &Report, fresh: &Report) {
    assert_eq!(cached.decision, fresh.decision);
    assert_eq!(cached.results.len(), fresh.results.len());
    for (left, right) in cached.results.iter().zip(&fresh.results) {
        assert_eq!(json!(left.requirement), json!(right.requirement));
        assert_eq!(left.outcome, right.outcome);
        assert_eq!(left.witness.is_some(), right.witness.is_some());
    }
}

async fn compare(dir: &Path, bytes: &[u8], reused: usize) -> GraphReport {
    let run = |fresh| check(bytes, 5000, Some(CacheOptions { dir, fresh }), true);
    let cached = run(false).await.unwrap();
    let fresh = run(true).await.unwrap();
    assert_eq!(cached.decision, fresh.decision);
    assert_eq!(cached.exit_code, fresh.exit_code);
    assert_eq!(cached.calls.len(), 4);
    assert_eq!(fresh.calls.len(), 4);
    for (a, b) in cached.calls.iter().zip(&fresh.calls) {
        assert_eq!(a.name, b.name);
        same_claims(&a.callee, &b.callee);
        same_claims(&a.precondition, &b.precondition);
    }
    let caller = cached.abstract_caller.as_ref().unwrap();
    let reference = fresh.abstract_caller.as_ref().unwrap();
    same_claims(caller, reference);
    assert_eq!(caller.results.len(), 2);
    assert_eq!(caller.cache.as_ref().unwrap().reused, reused);
    assert_eq!(reference.cache.as_ref().unwrap().reused, 0);
    assert!(reference.cache.as_ref().unwrap().forced_fresh);
    match (&cached.concrete_caller, &fresh.concrete_caller) {
        (Some(a), Some(b)) => {
            assert!(a.cache.is_none() && b.cache.is_none());
            same_claims(a, b);
        }
        (None, None) => {}
        _ => panic!("cache use changed whether refinement ran"),
    }
    cached
}

fn keys(graph: &GraphReport) -> Vec<&str> {
    graph
        .abstract_caller
        .as_ref()
        .unwrap()
        .results
        .iter()
        .map(|finding| finding.cache.as_ref().unwrap().key.as_str())
        .collect()
}

#[tokio::test]
async fn a_weaker_contract_requires_new_abstract_checks_and_fresh_refinement() {
    let store = tempfile::tempdir().unwrap();
    let dir = &store.path().join("proofs");
    let original = compare(dir, PAYMENT, 0).await;
    assert_eq!(original.decision, Decision::Pass);

    // Simulate a trusted SUM revision allowing underpayment. The cap is
    // still provable abstractly. Only the exact body settles the full amount.
    let mut graph: Value = serde_json::from_slice(PAYMENT).unwrap();
    graph["calls"][0]["contract"]["ensures"] = json!({"le":[
        {"ref":"total"},{"add":[{"ref":"left"},{"ref":"right"}]}
    ]});
    for (decision, reused) in [(Decision::Pass, 0), (Decision::Fail, 1)] {
        if decision == Decision::Fail {
            graph["calls"][0]["implementation"]["bindings"][0]["value"] = json!({"u64":0});
        }
        let result = compare(dir, &serde_json::to_vec(&graph).unwrap(), reused).await;
        assert_ne!(result.contracts_sha256, original.contracts_sha256);
        for (old, new) in keys(&original).iter().zip(keys(&result)) {
            assert_ne!(*old, new);
        }
        let abstract_report = result.abstract_caller.unwrap();
        assert_eq!(abstract_report.decision, Decision::Fail);
        let full = &abstract_report.results[0];
        assert_eq!(full.requirement.id, "PAY-01");
        assert_eq!(full.outcome, Outcome::Refuted);
        assert!(full.witness.is_some());
        assert!(!full.cache.as_ref().unwrap().reused);
        let cap = &abstract_report.results[1];
        assert_eq!(cap.requirement.id, "PAY-02");
        assert_eq!(cap.outcome, Outcome::Proven);
        assert_eq!(cap.cache.as_ref().unwrap().reused, reused == 1);
        let exact = result.concrete_caller.unwrap();
        assert_eq!(result.decision, decision);
        assert_eq!(exact.decision, decision);
        assert_eq!(exact.results.len(), 2);
        let first = if decision == Decision::Pass {
            Outcome::Proven
        } else {
            Outcome::Refuted
        };
        assert_eq!(exact.results[0].outcome, first);
        assert_eq!(exact.results[1].outcome, Outcome::Proven);
    }
    let restored = compare(dir, PAYMENT, 2).await;
    assert_eq!(keys(&original), keys(&restored));
    assert_eq!(restored.decision, Decision::Pass);
    assert!(restored.concrete_caller.is_none());
}

#[tokio::test]
async fn widening_the_sum_result_requires_explicit_conversion_and_new_proofs() {
    let store = tempfile::tempdir().unwrap();
    let dir = &store.path().join("proofs");
    let original = compare(dir, PAYMENT, 0).await;
    let mut graph: Value = serde_json::from_slice(PAYMENT).unwrap();
    let sum = &mut graph["calls"][0];
    sum["contract"]["result"]["type"] = json!("u128");
    let wide = json!({"wide":{"add":[{"ref":"left"},{"ref":"right"}]}});
    sum["contract"]["ensures"] = json!({"eq":[{"ref":"total"},wide]});
    sum["implementation"]["bindings"][0]["value"] = wide;

    // The old caller cannot assign a u128 result to its u64 observation.
    let bad = serde_json::to_vec(&graph).unwrap();
    for fresh in [false, true] {
        let error = check(&bad, 5000, Some(CacheOptions { dir, fresh }), true)
            .await
            .unwrap_err();
        assert!(error.contains("expected U64, found U128"), "{error}");
    }
    graph["bindings"][0]["value"] = json!({"narrow":{"ref":"combined"}});
    let changed = compare(dir, &serde_json::to_vec(&graph).unwrap(), 0).await;
    assert_eq!(changed.decision, Decision::Pass);
    assert!(changed.concrete_caller.is_none());
    assert_ne!(original.contracts_sha256, changed.contracts_sha256);
    for (old, new) in keys(&original).iter().zip(keys(&changed)) {
        assert_ne!(*old, new);
    }
    let restored = compare(dir, PAYMENT, 2).await;
    assert_eq!(restored.decision, Decision::Pass);
    assert_eq!(keys(&original), keys(&restored));
}
