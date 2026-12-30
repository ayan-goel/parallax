use super::{repair, split};
use crate::policy::{Decision, Outcome};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../../examples/fees/spec.json");
const GOOD: &[u8] = include_bytes!("../../../../examples/fees/correct.json");
const BAD: &[u8] = include_bytes!("../../../../examples/fees/threshold.json");

fn plan(cases: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({"version":1, "id":"FEE-01", "cases":cases})).unwrap()
}

fn partition() -> Vec<u8> {
    plan(json!([{"ref":"enterprise"},{"not":{"ref":"enterprise"}}]))
}

fn edit(source: &[u8], path: &str, value: Value) -> Vec<u8> {
    let mut doc: Value = serde_json::from_slice(source).unwrap();
    *doc.pointer_mut(path).unwrap() = value;
    serde_json::to_vec(&doc).unwrap()
}

#[tokio::test]
async fn split_preserves_all_original_claims_and_checks_each_case_fresh() {
    let mut result = split(SPEC, GOOD, &partition(), 5000).await.unwrap();
    assert_eq!(result.exit_code, 0, "{:?}", result.diagnostic);
    assert!(!result.release_authority);
    assert_eq!(result.original.results.len(), 5);
    assert_eq!(result.original.decision, Decision::Pass);
    assert_eq!(result.obligations.results.len(), 3);
    let assertion = json!(result.original.results[0].requirement.assert);
    for (i, case) in result.obligations.results.iter().enumerate() {
        assert!(!case.requirement.approved);
        assert_eq!(case.outcome, Outcome::Proven);
        assert_eq!(case.queries[0].status, "sat");
        assert_eq!(case.queries[1].status, "unsat");
        if i > 0 {
            assert_eq!(json!(case.requirement.assert), assertion);
        }
    }
    // Exercise the conflict policy separately from solver behavior.
    result.obligations.results[1].outcome = Outcome::Refuted;
    assert_eq!(
        super::split::classify(
            &super::assessment::Assessment::from(&result.original),
            &super::assessment::Assessment::from(&result.obligations),
            &result.id,
            None,
            None,
        )
        .0,
        3
    );
}

#[tokio::test]
async fn missing_equality_cannot_hide_a_counterexample() {
    let hole = plan(json!([
        {"not":{"ref":"enterprise"}},
        {"and":[{"ref":"enterprise"},{"lt":[{"ref":"monthly_volume"},{"u64":100000000}]}]}
    ]));
    for (model, expected) in [(GOOD, 2), (BAD, 1)] {
        let result = split(SPEC, model, &hole, 5000).await.unwrap();
        assert_eq!(result.exit_code, expected);
        let checks = &result.obligations.results;
        assert_eq!(checks[0].outcome, Outcome::Refuted);
        let point = checks[0].witness.as_ref().unwrap();
        assert_eq!(point.inputs["enterprise"], "true");
        assert_eq!(point.inputs["monthly_volume"], "100000000");
        assert!(checks[1..].iter().all(|f| f.outcome == Outcome::Proven));
    }
}

#[tokio::test]
async fn case_predicates_must_be_defined_exactly_where_the_claim_applies() {
    // FEE-02 admits only enterprise volume above 100,000,000. Subtracting
    // 100,000,001 is safe there even though it underflows at zero volume.
    for (floor, expected) in [(100_000_001, 0), (100_000_002, 2)] {
        let first = json!({"eq":[
            {"sub":[{"ref":"monthly_volume"},{"u64":floor}]}, {"u64":0}
        ]});
        let cases = json!([first, {"not":first}]);
        let proposal = edit(&plan(cases), "/id", json!("FEE-02"));
        let result = split(SPEC, GOOD, &proposal, 5000).await.unwrap();
        assert_eq!(result.exit_code, expected);
        if expected == 2 {
            let coverage = &result.obligations.results[0];
            assert_eq!(coverage.outcome, Outcome::Refuted);
            let point = coverage.witness.as_ref().unwrap();
            assert_eq!(point.inputs["monthly_volume"], "100000001");
        }
    }
}

#[tokio::test]
async fn infeasible_cases_and_private_names_do_not_count_as_proofs() {
    let vacuous = plan(json!([{"bool":true},{"bool":false}]));
    let result = split(SPEC, GOOD, &vacuous, 5000).await.unwrap();
    assert_eq!(result.exit_code, 2);
    assert_eq!(result.obligations.results[0].outcome, Outcome::Proven);
    assert_eq!(result.obligations.results[2].outcome, Outcome::Unknown);
    let hidden = plan(json!([{"defined":{"ref":"new_fee"}},{"bool":true}]));
    let result = split(SPEC, GOOD, &hidden, 5000).await.unwrap();
    assert_eq!(result.exit_code, 2);
    assert_eq!(result.obligations.results[0].outcome, Outcome::Unsupported);
    for bad in [
        plan(json!([])),
        plan(json!([{"bool":true}])),
        plan(json!(vec![json!({"bool":true}); 17])),
        edit(&partition(), "/id", json!("ABSENT")),
        edit(&partition(), "/version", json!(2)),
    ] {
        assert!(split(SPEC, GOOD, &bad, 5000).await.is_err());
    }
}

#[tokio::test]
async fn repair_reproduces_a_required_violation_under_the_frozen_manifest() {
    let result = repair(SPEC, BAD, GOOD, 5000).await.unwrap();
    assert_eq!(result.exit_code, 0, "{:?}", result.diagnostic);
    assert!(!result.release_authority);
    assert_eq!(result.original.decision, Decision::Fail);
    assert_eq!(result.replacement.decision, Decision::Pass);
    assert_eq!(result.binding.as_deref(), Some("eligible"));
    assert_eq!(result.location.as_deref(), Some("/bindings/0/value"));
    assert_eq!(result.diagnoses.len(), 1);
    let point = &result.diagnoses[0];
    assert_eq!(point.id, "FEE-01");
    assert_eq!(point.inputs["monthly_volume"], "100000000");
    assert!(point.dependencies.iter().any(|b| b == "eligible"));
    assert_ne!(point.before["old_fee"], point.before["new_fee"]);
    let after = point.after.as_ref().unwrap();
    assert_eq!(point.before["old_fee"], after["old_fee"]);
    assert_eq!(after["old_fee"], after["new_fee"]);
    assert_eq!(point.repaired, Some(true));
    assert_eq!(result.original.spec_sha256, result.replacement.spec_sha256);
    assert_eq!(result.replacement.results.len(), 5);
    for (old, new) in result
        .original
        .results
        .iter()
        .zip(&result.replacement.results)
    {
        assert_eq!(json!(old.requirement), json!(new.requirement));
        assert_eq!(new.queries.len(), 2);
    }
}

#[tokio::test]
async fn fixing_one_witness_does_not_excuse_a_different_failure() {
    let no_discount = edit(BAD, "/bindings/0/value", json!({"bool":false}));
    let result = repair(SPEC, BAD, &no_discount, 5000).await.unwrap();
    assert_eq!(result.exit_code, 1);
    assert_eq!(result.diagnoses[0].repaired, Some(true));
    assert_eq!(result.replacement.results[0].outcome, Outcome::Proven);
    assert_eq!(result.replacement.results[1].outcome, Outcome::Refuted);
}

#[tokio::test]
async fn proof_alone_cannot_authorize_a_broad_edit_or_missing_review() {
    let broad = edit(
        GOOD,
        "/bindings/1/value",
        json!({"wide":{"add":[{"ref":"amount"},{"u64":0}]}}),
    );
    let result = repair(SPEC, BAD, &broad, 5000).await.unwrap();
    assert_eq!(result.exit_code, 2);
    assert!(result.binding.is_none());
    assert_eq!(result.replacement.decision, Decision::Pass);
    let draft = edit(SPEC, "/requirements/3/approved", json!(false));
    let result = repair(&draft, BAD, GOOD, 5000).await.unwrap();
    assert_eq!(result.exit_code, 2);
    assert_eq!(result.original.decision, Decision::Fail);
    assert_eq!(result.replacement.decision, Decision::Incomplete);
    let result = repair(SPEC, BAD, GOOD, 0).await.unwrap();
    assert_eq!(result.exit_code, 2);
    assert!(result.diagnoses.is_empty());
}
