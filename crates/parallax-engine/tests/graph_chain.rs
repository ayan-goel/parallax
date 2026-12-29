//! A shared helper revision must invalidate proofs through every intermediate site.

use std::path::Path;

use parallax_engine::{
    composition::graph::check,
    policy::{Decision, Outcome},
    verify::{CacheOptions, Report},
};
use serde_json::{json, Value};

const PAYMENT: &[u8] = include_bytes!("../../../examples/graph/payment.json");

fn callers() -> [Value; 2] {
    let mut chain: Value = serde_json::from_slice(PAYMENT).unwrap();
    let cap = chain["calls"][3].clone();
    assert_eq!(cap["contract"]["id"], "CAP");

    // A second caller checks the cap directly and splits locally.
    let mut direct = chain.clone();
    direct["calls"] = json!([cap]);
    direct["bindings"] = json!([
        {"name":"merchant","value":{"div":[{"ref":"capped"},2]}},
        {"name":"reserve","value":{"sub":[{"ref":"capped"},{"ref":"merchant"}]}},
        {"name":"disbursed","value":{"add":[{"ref":"merchant"},{"ref":"reserve"}]}}
    ]);

    // Insert four idempotent caps before the existing shared dependency.
    // Every result reaches the caller through both branches of the diamond.
    let calls = chain["calls"].as_array_mut().unwrap();
    let mut predecessor = String::from("gross");
    for i in 0..4 {
        let mut site = cap.clone();
        site["name"] = json!(format!("stage{i}"));
        site["arguments"] = json!([predecessor]);
        predecessor = format!("stage{i}");
        calls.push(site);
    }
    calls[3]["arguments"] = json!([predecessor]);
    [chain, direct]
}

async fn verify(graph: &Value, dir: &Path, fresh: bool, reuse: bool) -> Report {
    let bytes = serde_json::to_vec(graph).unwrap();
    let run = check(&bytes, 5000, Some(CacheOptions { dir, fresh }), false)
        .await
        .unwrap();
    assert_eq!(run.decision, Decision::Pass);
    assert_eq!(run.calls.len(), graph["calls"].as_array().unwrap().len());
    if run.calls.len() == 8 {
        assert_eq!(run.calls[7].name, "combined");
        assert_eq!(
            run.calls[7].dependencies,
            ["capped", "merchant", "reserve", "stage0", "stage1", "stage2", "stage3"]
        );
    }
    for site in run.calls {
        for proof in [site.callee, site.precondition] {
            assert!(proof.cache.is_none());
            assert_eq!(proof.results[0].outcome, Outcome::Proven);
            assert_eq!(proof.results[0].queries.len(), 2);
        }
    }
    let caller = run.abstract_caller.unwrap();
    assert_eq!(caller.cache.as_ref().unwrap().forced_fresh, fresh);
    assert_eq!(caller.results.len(), 2);
    for (result, id) in caller.results.iter().zip(["PAY-01", "PAY-02"]) {
        assert_eq!(result.requirement.id, id);
        assert_eq!(result.outcome, Outcome::Proven);
        let record = result.cache.as_ref().unwrap();
        assert_eq!(record.reused, reuse);
        assert_eq!(record.solver_calls, if reuse { 0 } else { 2 });
        assert_eq!(record.origin_spec_sha256, caller.spec_sha256);
        assert_eq!(record.origin_model_sha256, caller.model_sha256);
    }
    caller
}

fn compare(actual: &Report, fresh: &Report, same_keys: bool) {
    for (a, b) in actual.results.iter().zip(&fresh.results) {
        assert_eq!(a.requirement.id, b.requirement.id);
        assert_eq!(a.outcome, b.outcome);
        let a = a.cache.as_ref().unwrap();
        let b = b.cache.as_ref().unwrap();
        // A metadata-only revision must change the key even when Z3 sees
        // precisely the same formulas.
        assert_eq!(a.smt_prefix, b.smt_prefix);
        assert_eq!(a.key == b.key, same_keys);
    }
}

#[tokio::test]
async fn shared_contract_revision_invalidates_direct_and_transitive_callers() {
    let temp = tempfile::tempdir().unwrap();
    let store = temp.path().join("store");
    for mut graph in callers() {
        let fresh = verify(&graph, &store, true, false).await;
        let warm = verify(&graph, &store, false, true).await;
        compare(&warm, &fresh, true);

        for call in graph["calls"].as_array_mut().unwrap() {
            if call["contract"]["id"] == "CAP" {
                call["contract"]["revision"] = json!(2);
            }
        }
        let changed = verify(&graph, &store, false, false).await;
        let rechecked = verify(&graph, &store, true, false).await;
        compare(&changed, &rechecked, true);
        compare(&changed, &fresh, false);
    }
}
