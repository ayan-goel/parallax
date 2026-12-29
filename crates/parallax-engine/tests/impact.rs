use parallax_engine::{
    eval::evaluate,
    impact::{analyze, Action, ImpactReport},
    policy::{Decision, Outcome},
    verify::verify,
};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");
const CORRECT: &[u8] = include_bytes!("../../../examples/fees/correct.json");
const THRESHOLD: &[u8] = include_bytes!("../../../examples/fees/threshold.json");

fn parse(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}

async fn compare(spec: Value, model: Value) -> ImpactReport {
    let report = analyze(
        SPEC,
        CORRECT,
        &serde_json::to_vec(&spec).unwrap(),
        &serde_json::to_vec(&model).unwrap(),
        5000,
    )
    .await
    .unwrap();
    for claim in &report.claims {
        if claim.action == Action::ReuseCandidate {
            assert_eq!(claim.prediction_validated, Some(true), "{claim:?}");
            assert_eq!(claim.outcome, Outcome::Proven);
        } else {
            assert!(claim.prediction_validated.is_none());
        }
    }
    report
}

#[tokio::test]
async fn threshold_edit_recomputes_every_claim_and_predicts_only_one_independent_proof() {
    let report = analyze(SPEC, CORRECT, SPEC, THRESHOLD, 5000).await.unwrap();
    assert_eq!(report.before.decision, Decision::Pass);
    assert_eq!(report.after.decision, Decision::Fail);
    assert_eq!(report.before_solver_calls, 10);
    assert_eq!(report.after_solver_calls, 10);
    for (i, claim) in report.claims.iter().enumerate() {
        assert_eq!(claim.id, format!("FEE-0{}", i + 1));
        assert_eq!(claim.solver_calls, 2);
        let deps = claim.after.as_ref().unwrap();
        assert!(!deps.feasibility.iter().any(|f| f.starts_with("model.")));
        if i == 2 {
            assert_eq!(claim.action, Action::ReuseCandidate);
            assert_eq!(claim.prediction_validated, Some(true));
            assert!(!deps
                .violation
                .iter()
                .any(|f| f == "model.eligible" || f == "model.new_fee"));
            assert!(deps
                .violation
                .iter()
                .any(|f| f == "definition.reference_standard"));
        } else {
            assert_eq!(claim.action, Action::Rerun);
            assert_eq!(
                claim.path,
                [
                    format!("requirement.{}.assert", claim.id),
                    "model.new_fee".to_owned(),
                    "model.eligible".to_owned()
                ]
            );
            assert!(deps.violation.iter().any(|f| f == "model.reduced_fee"));
        }
    }
    let json = serde_json::to_value(&report).unwrap();
    assert!(json["before_facts"]["model.eligible"]["expression"]["and"][1]["lt"].is_array());
    assert!(json["after_facts"]["model.eligible"]["expression"]["and"][1]["le"].is_array());
    for (actual, model) in [(&report.before, CORRECT), (&report.after, THRESHOLD)] {
        let expected = verify(SPEC, model, 5000).await.unwrap();
        assert_eq!(expected.decision, actual.decision);
        assert_eq!(expected.smt_prefix, actual.smt_prefix);
        assert_eq!(expected.results.len(), actual.results.len());
        for (left, right) in expected.results.iter().zip(&actual.results) {
            assert_eq!(left.requirement.id, right.requirement.id);
            assert_eq!(left.outcome, right.outcome);
        }
    }
    let example = json!({"amount":"10000","monthly_volume":"100000000","enterprise":"true"});
    let point = evaluate(
        &serde_json::from_slice(SPEC).unwrap(),
        &serde_json::from_slice(THRESHOLD).unwrap(),
        &serde_json::from_value(example).unwrap(),
    )
    .unwrap();
    assert_eq!(point.outputs["old_fee"].as_deref(), Some("290"));
    assert_eq!(point.outputs["new_fee"].as_deref(), Some("250"));
    assert_eq!(point.checks["FEE-01"].assertion, Some(false));
}

#[tokio::test]
async fn shared_helper_and_definition_invalidate_only_their_transitive_users() {
    let mut model = parse(CORRECT);
    model["bindings"][1]["value"] = json!({"wide":{"add":[{"ref":"amount"},{"u64":0}]}});
    let report = compare(parse(SPEC), model).await;
    assert_eq!(report.after.decision, Decision::Pass);
    for claim in report.claims {
        assert_eq!(claim.action, Action::Rerun);
        assert_eq!(claim.path.last().unwrap(), "model.wide_amount");
    }
    let mut spec = parse(SPEC);
    spec["definitions"][0]["value"] = json!({"ref":"enterprise"});
    let report = compare(spec, parse(CORRECT)).await;
    for claim in &report.claims[..2] {
        assert_eq!(claim.path.last().unwrap(), "definition.discount_applies");
        assert!(claim.path[0].ends_with(".when"));
    }
    assert!(report.claims[2..]
        .iter()
        .all(|c| c.action == Action::ReuseCandidate));
}

#[tokio::test]
async fn irrelevant_reordering_and_unused_bindings_do_not_hide_validation_errors() {
    let mut model = parse(CORRECT);
    let bindings = model["bindings"].as_array_mut().unwrap();
    bindings.swap(0, 1);
    bindings.insert(0, json!({"name":"discount_applies","value":{"bool":false}}));
    let report = compare(parse(SPEC), model.clone()).await;
    assert_ne!(report.before.smt_prefix, report.after.smt_prefix);
    assert!(report
        .claims
        .iter()
        .all(|f| f.action == Action::ReuseCandidate));
    model["bindings"][0]["value"] = json!({"ref":"absent"});
    let report = compare(parse(SPEC), model).await;
    assert!(report
        .claims
        .iter()
        .all(|f| f.action == Action::Rerun && f.outcome == Outcome::Unsupported));
    assert_eq!(report.after_solver_calls, 0);
    assert!(report.after_facts.is_none());
}

#[tokio::test]
async fn changed_approvals_revisions_and_claim_sets_are_matched_by_id() {
    let mut spec = parse(SPEC);
    let claims = spec["requirements"].as_array_mut().unwrap();
    claims[0]["approved"] = json!(false);
    claims[1]["required"] = json!(false);
    claims[2]["revision"] = json!(2);
    claims[3]["id"] = json!("new");
    claims.reverse();
    let report = compare(spec, parse(CORRECT)).await;
    assert_eq!(report.after.decision, Decision::Incomplete);
    assert_eq!(report.removed, ["FEE-04"]);
    assert_eq!(report.claims[0].id, "FEE-05");
    assert_eq!(report.claims[0].action, Action::ReuseCandidate);
    assert_eq!(report.claims[1].path, ["requirements"]);
    assert_eq!(report.claims[2].path, ["revision"]);
    assert_eq!(report.claims[3].path, ["required"]);
    assert_eq!(report.claims[4].path, ["approved"]);
}

#[tokio::test]
async fn changed_input_width_and_distinct_namespaces_are_visible() {
    // Same spelling in three namespaces must not replace the assertion or guard.
    let spec = json!({
        "version":1,"scope":"synthetic",
        "inputs":[{"name":"when","type":"u64"}],
        "outputs":[{"name":"assert","type":"bool"}],
        "definitions":[{"name":"helper","value":{"bool":true}}],
        "requirements":[
            {"id":"model","revision":1,"approved":true,"required":true,"description":"output","assert":{"ref":"assert"}},
            {"id":"input","revision":1,"approved":true,"required":true,"description":"reference","when":{"ref":"helper"},"assert":{"bool":true}}
        ]
    });
    let model = json!({"version":1,"bindings":[
        {"name":"helper","value":{"defined":{"ref":"when"}}},
        {"name":"assert","value":{"ref":"helper"}}
    ]});
    let mut revised = model.clone();
    revised["bindings"][0]["value"] = json!({"bool":false});
    let old = serde_json::to_vec(&spec).unwrap();
    let base = serde_json::to_vec(&model).unwrap();
    let report = analyze(
        &old,
        &base,
        &old,
        &serde_json::to_vec(&revised).unwrap(),
        5000,
    )
    .await
    .unwrap();
    assert_eq!(
        report.claims[0].path,
        ["requirement.model.assert", "model.assert", "model.helper"]
    );
    assert_eq!(report.claims[0].outcome, Outcome::Refuted);
    assert_eq!(report.claims[1].action, Action::ReuseCandidate);
    let mut changed = spec;
    changed["inputs"][0]["type"] = json!("u128");
    let report = analyze(
        &old,
        &base,
        &serde_json::to_vec(&changed).unwrap(),
        &base,
        5000,
    )
    .await
    .unwrap();
    assert!(report
        .claims
        .iter()
        .all(|f| f.action == Action::Rerun && f.path == ["inputs"]));
}

#[tokio::test]
async fn a_refuted_or_unrun_check_never_becomes_a_reuse_candidate() {
    let report = analyze(SPEC, THRESHOLD, SPEC, THRESHOLD, 5000)
        .await
        .unwrap();
    assert_eq!(report.claims[0].path, ["outcome"]);
    assert_eq!(report.claims[0].action, Action::Rerun);
    let report = analyze(SPEC, CORRECT, SPEC, CORRECT, 0).await.unwrap();
    assert_eq!(
        (report.before_solver_calls, report.after_solver_calls),
        (0, 0)
    );
    assert!(report
        .claims
        .iter()
        .all(|c| c.action == Action::Rerun && c.outcome == Outcome::Unknown));
}
