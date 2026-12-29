use std::{fs, path::Path};

use parallax_engine::{
    policy::Outcome,
    verify::{verify, verify_cached, CacheOptions, Report},
};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");
const GOOD: &[u8] = include_bytes!("../../../examples/fees/correct.json");
const BUG: &[u8] = include_bytes!("../../../examples/fees/threshold.json");

async fn run(dir: &Path, spec: &[u8], model: &[u8], timeout: u64, fresh: bool) -> Report {
    verify_cached(spec, model, timeout, CacheOptions { dir, fresh })
        .await
        .unwrap()
}

fn counts(report: &Report, hits: usize, calls: usize) {
    let stats = report.cache.as_ref().unwrap();
    assert_eq!(report.version, 2);
    assert_eq!((stats.reused, stats.solver_calls), (hits, calls));
    assert!(report.smt_prefix.is_empty());
}

#[tokio::test]
async fn sequence_matches_fresh_outcomes_and_preserves_provenance() {
    let dir = tempfile::tempdir().unwrap();
    let mut origins = Vec::new();
    for (model, hits, calls, force) in [
        (GOOD, 0, 10, false),
        (GOOD, 5, 0, false),
        (BUG, 1, 8, false),
        (BUG, 4, 2, false),
        (GOOD, 5, 0, false),
        (GOOD, 0, 10, true),
    ] {
        let cold = verify(SPEC, model, 5000).await.unwrap();
        let checked = run(&dir.path().join("private"), SPEC, model, 5000, force).await;
        counts(&checked, hits, calls);
        assert_eq!(cold.decision, checked.decision);
        assert!(serde_json::to_value(&cold).unwrap().get("cache").is_none());
        for (base, actual) in cold.results.iter().zip(&checked.results) {
            assert_eq!(base.requirement.id, actual.requirement.id);
            assert_eq!(base.outcome, actual.outcome);
            let record = actual.cache.as_ref().unwrap();
            assert!(record.smt_prefix.starts_with("(set-logic"));
            if record.reused {
                assert_eq!(actual.outcome, Outcome::Proven);
                assert!(origins.contains(&record.origin_model_sha256));
                assert_eq!(record.solver_calls, 0);
            }
            if hits == 1 {
                assert_eq!(record.reused, actual.requirement.id == "FEE-03");
            }
        }
        origins.push(checked.model_sha256);
    }
}

#[tokio::test]
async fn domain_scope_review_settings_and_unrelated_ordering_are_accounted_for() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("private");
    let dir = path.as_path();
    let first = run(dir, SPEC, GOOD, 5000, false).await;
    counts(&first, 0, 10);
    let mut model: Value = serde_json::from_slice(GOOD).unwrap();
    let bindings = model["bindings"].as_array_mut().unwrap();
    bindings.swap(0, 1);
    bindings.push(json!({"name":"unused","value":{"u64":42}}));
    counts(
        &run(dir, SPEC, &serde_json::to_vec(&model).unwrap(), 5000, false).await,
        5,
        0,
    );
    let mut bad = model.clone();
    bad["bindings"][5]["value"] = json!({"ref":"absent"});
    let broken = run(dir, SPEC, &serde_json::to_vec(&bad).unwrap(), 5000, false).await;
    counts(&broken, 0, 0);
    assert_eq!(broken.exit_code, 2);

    let mut spec: Value = serde_json::from_slice(SPEC).unwrap();
    spec["requirements"][0]["approved"] = json!(false);
    let draft = run(dir, &serde_json::to_vec(&spec).unwrap(), GOOD, 5000, false).await;
    counts(&draft, 4, 2);
    assert_eq!(draft.exit_code, 2);
    spec["requirements"][0]["approved"] = json!(true);
    spec["requirements"][0]["revision"] = json!(2);
    counts(
        &run(dir, &serde_json::to_vec(&spec).unwrap(), GOOD, 5000, false).await,
        4,
        2,
    );
    spec["scope"] = json!("another domain");
    counts(
        &run(dir, &serde_json::to_vec(&spec).unwrap(), GOOD, 5000, false).await,
        0,
        10,
    );
    counts(&run(dir, SPEC, GOOD, 5001, false).await, 0, 10);
    let exhausted = run(dir, SPEC, GOOD, 0, false).await;
    counts(&exhausted, 0, 0);
    assert_eq!(exhausted.exit_code, 2);
}

#[tokio::test]
async fn corrupt_entry_forces_a_fresh_proof_then_recovers() {
    let tmp = tempfile::tempdir().unwrap();
    let first = run(&tmp.path().join("private"), SPEC, GOOD, 5000, false).await;
    let key = &first.results[2].cache.as_ref().unwrap().key;
    let path = tmp.path().join("private").join(format!("{key}.json"));
    fs::write(path, b"{").unwrap();
    let next = run(&tmp.path().join("private"), SPEC, GOOD, 5000, false).await;
    counts(&next, 4, 2);
    assert!(next.results[2]
        .cache
        .as_ref()
        .unwrap()
        .reason
        .contains("envelope"));
    counts(
        &run(&tmp.path().join("private"), SPEC, GOOD, 5000, false).await,
        5,
        0,
    );
}
