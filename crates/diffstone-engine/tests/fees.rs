use diffstone_engine::{
    policy::{Decision, Outcome},
    verify::{verify, Report},
};
use serde_json::{json, Value};

#[path = "../../../examples/fees/before.rs"]
mod before;
#[path = "../../../examples/fees/threshold.rs"]
mod threshold;

const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");
const CORRECT: &[u8] = include_bytes!("../../../examples/fees/correct.json");
const THRESHOLD: &[u8] = include_bytes!("../../../examples/fees/threshold.json");

async fn run(spec: &[u8], model: &[u8]) -> Report {
    verify(spec, model, 5000).await.unwrap()
}

#[tokio::test]
async fn full_domain_and_strict_threshold() {
    let good = run(SPEC, CORRECT).await;
    assert_eq!(good.decision, Decision::Pass, "{:?}", good.results);
    assert_eq!(good.results.len(), 5);
    for finding in good.results {
        assert_eq!(finding.outcome, Outcome::Proven);
        assert_eq!(finding.queries[0].status, "sat");
        assert_eq!(finding.queries[1].status, "unsat");
    }
    let bad = run(SPEC, THRESHOLD).await;
    assert_eq!(bad.decision, Decision::Fail);
    assert_eq!(good.spec_sha256, bad.spec_sha256);
    assert_ne!(good.model_sha256, bad.model_sha256);
    assert_eq!(bad.results[0].outcome, Outcome::Refuted);
    assert!(bad.results[1..]
        .iter()
        .all(|f| f.outcome == Outcome::Proven));
    let point = bad.results[0].witness.as_ref().unwrap();
    assert_eq!(point.inputs["enterprise"], "true");
    assert_eq!(point.inputs["monthly_volume"], "100000000");
    let amount = point.inputs["amount"].parse().unwrap();
    let volume = point.inputs["monthly_volume"].parse().unwrap();
    let old = before::fee_cents(amount, volume, true);
    let new = threshold::fee_cents(amount, volume, true);
    assert_ne!(old, new);
    assert_eq!(point.outputs["old_fee"], Some(old.to_string()));
    assert_eq!(point.outputs["new_fee"], Some(new.to_string()));
    assert_eq!(point.checks["FEE-01"].assertion, Some(false));
}

#[tokio::test]
async fn preflight_and_zero_budget_preserve_the_whole_manifest() {
    let invalid = run(SPEC, br#"{"version":1,"bindings":[]}"#).await;
    assert_eq!(invalid.exit_code, 2);
    assert!(invalid.diagnostic.unwrap().contains("missing output"));
    assert_eq!(invalid.results.len(), 5);
    assert!(invalid
        .results
        .iter()
        .all(|f| f.outcome == Outcome::Unsupported));
    let exhausted = verify(SPEC, CORRECT, 0).await.unwrap();
    assert_eq!(exhausted.exit_code, 2);
    assert_eq!(exhausted.results.len(), 5);
    assert!(exhausted
        .results
        .iter()
        .all(|f| f.outcome == Outcome::Unknown));
    assert!(verify(b"{}", CORRECT, 0).await.is_err());
}

#[tokio::test]
async fn vacuous_partial_and_draft_guards_cannot_pass() {
    let mut spec: Value = serde_json::from_slice(SPEC).unwrap();
    spec["requirements"][0]["when"] = json!({"bool":false});
    spec["requirements"][1]["when"] =
        json!({"le":[{"u64":0},{"sub":[{"ref":"amount"},{"u64":1}]}]});
    spec["requirements"][1]["assert"] = json!({"bool":true});
    spec["requirements"][2]["approved"] = json!(false);
    let report = run(&serde_json::to_vec(&spec).unwrap(), CORRECT).await;
    assert_eq!(report.decision, Decision::Incomplete);
    assert_eq!(report.results[0].queries.len(), 1);
    assert_eq!(report.results[0].outcome, Outcome::Unknown);
    assert!(report.results[1]
        .reason
        .as_ref()
        .unwrap()
        .contains("undefined"));
    assert_eq!(report.results[2].outcome, Outcome::Proven);
    spec["requirements"] = json!([]);
    assert_eq!(
        run(&serde_json::to_vec(&spec).unwrap(), CORRECT)
            .await
            .exit_code,
        2
    );
}

async fn mutate(index: usize, expr: Value) -> Report {
    let mut model: Value = serde_json::from_slice(CORRECT).unwrap();
    model["bindings"][index]["value"] = expr;
    run(SPEC, &serde_json::to_vec(&model).unwrap()).await
}

#[tokio::test]
async fn independent_reference_detects_bad_baseline_rate_membership_rounding_and_width() {
    let product = json!({"mul":[{"ref":"wide_amount"},250]});
    let wrong_rate = json!({"mul":[{"ref":"wide_amount"},251]});
    let nearest = json!({"add":[product,{"wide":{"u64":5000}}]});
    let fee = |x: Value| json!({"narrow":{"div":[x,10000]}});
    let no_membership = json!({"lt":[{"u64":100000000},{"ref":"monthly_volume"}]});
    let narrow = json!({"div":[{"mul":[{"ref":"amount"},250]},10000]});
    for (index, expr, expected) in [
        (2, fee(product), "FEE-03"),
        (3, fee(wrong_rate), "FEE-02"),
        (0, no_membership, "FEE-01"),
        (3, fee(nearest), "FEE-02"),
        (3, narrow, "FEE-05"),
    ] {
        let report = mutate(index, expr).await;
        assert_eq!(report.decision, Decision::Fail, "{expected}");
        let result = report
            .results
            .iter()
            .find(|f| f.requirement.id == expected)
            .unwrap();
        assert_eq!(result.outcome, Outcome::Refuted);
        assert!(result.witness.is_some());
    }
    let equivalent = mutate(3, json!({"div":[{"ref":"amount"},40]})).await;
    assert_eq!(equivalent.decision, Decision::Pass);
}
