//! Symbolic settlement obligations and concrete reproductions of ordering faults.
use parallax_engine::{
    policy::Outcome,
    system::induct,
    trace::{trace, Trace},
};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/settlement/spec.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/settlement/system.json");
const MODEL: &[u8] = include_bytes!("../../../examples/settlement/correct.json");

async fn check(model: &[u8], expected_fault: Option<&str>) {
    let run = induct(SPEC, model, SYSTEM, 5000).await.unwrap();
    assert_eq!(run.exit_code, u8::from(expected_fault.is_some()));
    let mut ids: Vec<_> = (1..=11).map(|i| format!("SET-{i:02}")).collect();
    ids.extend(["IND-BASE".into(), "IND-STEP".into()]);
    assert_eq!(run.report.results.len(), ids.len());
    for (id, result) in ids.iter().zip(&run.report.results) {
        assert_eq!(&result.requirement.id, id);
        assert!(result.requirement.approved && result.requirement.required);
        assert!(
            matches!(result.outcome, Outcome::Proven | Outcome::Refuted),
            "{id}: {:?}",
            result.reason
        );
        assert_eq!(result.queries[0].status, "sat");
        if result.outcome == Outcome::Refuted {
            assert!(result.witness.is_some());
            assert_eq!(result.queries[1].status, "sat");
        } else {
            assert_eq!(result.queries[1].status, "unsat");
        }
    }
    if let Some(id) = expected_fault {
        let result = run
            .report
            .results
            .iter()
            .find(|r| r.requirement.id == id)
            .unwrap();
        assert_eq!(result.outcome, Outcome::Refuted);
    }
}

#[tokio::test]
async fn all_settlement_guards_feasible_and_claims_proven() {
    check(MODEL, None).await;
}

// These histories use a payment of 100 and only refund key A.
async fn reproduce(binding: &str, change: Value, id: &str, events: &[(bool, u64)]) -> Trace {
    let mut model: Value = serde_json::from_slice(MODEL).unwrap();
    let entry = model["bindings"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|b| b["name"] == binding)
        .unwrap();
    assert_ne!(entry["value"], change);
    entry["value"] = change;
    let bytes = serde_json::to_vec(&model).unwrap();
    check(&bytes, Some(id)).await;
    let events: Vec<_> = events
        .iter()
        .map(|(settlement, amount)| {
            json!({
                "settlement":settlement.to_string(),"requested":amount.to_string(),"key_b":"false"
            })
        })
        .collect();
    let history = json!({"constants":{"paid":"100"},"events":events});
    let run = trace(SPEC, &bytes, SYSTEM, &serde_json::to_vec(&history).unwrap()).unwrap();
    assert_eq!(run.initial_invariant, Some(true));
    assert_eq!(run.stopped_reason, None);
    assert_eq!(run.unresolved_required, 0);
    assert_eq!(run.steps.len(), events.len());
    let (last, prefix) = run.steps.split_last().unwrap();
    assert!(prefix
        .iter()
        .all(|s| s.violated.is_empty() && s.post_invariant == Some(true)));
    assert!(last.violated.iter().any(|v| v == id));
    run
}

#[tokio::test]
async fn duplicate_notification_replenishes_spent_funds() {
    let run = reproduce(
        "fund",
        json!({"and":[{"ref":"settlement"},{"ref":"matches"}]}),
        "SET-03",
        &[(true, 100), (false, 40), (true, 100)],
    )
    .await;
    let last = &run.steps[2];
    assert_eq!(
        last.evaluation.outputs["next_balance"].as_deref(),
        Some("100")
    );
    assert_eq!(last.post_invariant, Some(false));
}

#[tokio::test]
async fn mismatched_amount_unlocks_unconfirmed_funds() {
    let run = reproduce(
        "matches",
        json!({"lt":[{"u64":0},{"ref":"requested"}]}),
        "SET-03",
        &[(true, 99)],
    )
    .await;
    assert_eq!(
        run.steps[0].evaluation.outputs["next_settled"].as_deref(),
        Some("true")
    );
}

#[tokio::test]
async fn early_request_burns_an_unused_key() {
    let run=reproduce("next_processed_a",json!({"or":[{"ref":"processed_a"},{"and":[{"not":{"ref":"settlement"}},{"not":{"ref":"key_b"}}]}]}),
        "SET-04",&[(false,40)]).await;
    assert_eq!(
        run.steps[0].evaluation.outputs["next_processed_a"].as_deref(),
        Some("true")
    );
}

#[test]
fn business_domain_matches_the_induction_hypothesis() {
    let spec: Value = serde_json::from_slice(SPEC).unwrap();
    let system: Value = serde_json::from_slice(SYSTEM).unwrap();
    let definition = spec["definitions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["name"] == "invariant")
        .unwrap();
    assert_eq!(definition["value"], system["invariant"]);
}
