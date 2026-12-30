//! Safety under overlapping intents and recovery, including concrete fault traces.
use parallax_engine::{
    policy::Outcome,
    system::induct,
    trace::{trace, Trace},
};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/reservations/spec.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/reservations/system.json");
const MODEL: &[u8] = include_bytes!("../../../examples/reservations/correct.json");
const HISTORY: &[u8] = include_bytes!("../../../examples/reservations/history.json");

async fn check(model: &[u8], faults: &[&str]) {
    let run = induct(SPEC, model, SYSTEM, 5000).await.unwrap();
    assert_eq!(run.exit_code, u8::from(!faults.is_empty()));
    let mut ids: Vec<_> = (1..=12).map(|n| format!("RSV-{n:02}")).collect();
    ids.extend(["IND-BASE".into(), "IND-STEP".into()]);
    assert_eq!(run.report.results.len(), ids.len());
    for (f, id) in run.report.results.iter().zip(ids) {
        assert_eq!(f.requirement.id, id);
        assert!(f.requirement.approved && f.requirement.required);
        let fault = faults.contains(&id.as_str());
        let expected = if fault {
            Outcome::Refuted
        } else {
            Outcome::Proven
        };
        assert_eq!(f.outcome, expected, "{id}: {:?}", f.reason);
        assert_eq!(f.queries[0].status, "sat");
        assert_eq!(f.queries[1].status, if fault { "sat" } else { "unsat" });
        assert_eq!(f.witness.is_some(), fault);
    }
}

fn history(model: &[u8]) -> Trace {
    let run = trace(SPEC, model, SYSTEM, HISTORY).unwrap();
    assert_eq!(run.initial_invariant, Some(true));
    assert_eq!(run.stopped_reason, None);
    assert_eq!(run.unresolved_required, 0);
    assert_eq!(run.steps.len(), 19);
    // Sum actual observed payments separately, including any invalid suffix.
    let mut paid = 0u128;
    for step in &run.steps {
        let outputs = &step.evaluation.outputs;
        paid += outputs["credit"].as_ref().unwrap().parse::<u128>().unwrap();
        assert_eq!(outputs["next_refunded"], Some(paid.to_string()));
    }
    run
}

fn mutate(binding: &str, value: Value) -> Vec<u8> {
    let mut model: Value = serde_json::from_slice(MODEL).unwrap();
    let entry = model["bindings"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|b| b["name"] == binding)
        .unwrap();
    assert_ne!(entry["value"], value);
    entry["value"] = value;
    serde_json::to_vec(&model).unwrap()
}

fn first_failure(run: &Trace, event: usize, id: &str, preserved: bool) {
    assert!(run.steps[..event - 1]
        .iter()
        .all(|s| s.violated.is_empty() && s.post_invariant == Some(true)));
    let step = &run.steps[event - 1];
    assert!(step.violated.iter().any(|v| v == id));
    assert_eq!(step.post_invariant, Some(preserved));
}

#[tokio::test]
async fn reservations_survive_crashes_and_do_not_pay_twice() {
    check(MODEL, &[]).await;
    let run = history(MODEL);
    assert_eq!(run.required_violations, 0);
    assert!(run.steps.iter().all(|s| s.post_invariant == Some(true)));
    let credits: Vec<_> = run
        .steps
        .iter()
        .filter_map(|s| {
            let credit = s.evaluation.outputs["credit"].as_deref().unwrap();
            (credit != "0").then_some((s.index, credit))
        })
        .collect();
    assert_eq!(credits, [(10, "60"), (11, "40")]);
    let final_state = &run.steps.last().unwrap().evaluation.outputs;
    for key in ["a", "b"] {
        assert_eq!(
            final_state[&format!("next_done_{key}")].as_deref(),
            Some("true")
        );
    }
}

#[test]
fn business_claims_and_induction_share_the_same_domain() {
    let spec: Value = serde_json::from_slice(SPEC).unwrap();
    let system: Value = serde_json::from_slice(SYSTEM).unwrap();
    let domain = spec["definitions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["name"] == "invariant")
        .unwrap();
    assert_eq!(domain["value"], system["invariant"]);
}

#[tokio::test]
async fn volatile_acknowledgements_cannot_replace_provider_receipts() {
    let model = mutate(
        "already_paid",
        json!({"if":[{"ref":"key_b"},{"ref":"ack_b"},{"ref":"ack_a"}]}),
    );
    check(&model, &["RSV-05", "RSV-11", "IND-STEP"]).await;
    let run = history(&model);
    first_failure(&run, 13, "RSV-05", false);
    assert_eq!(
        run.steps[12].evaluation.outputs["next_refunded"].as_deref(),
        Some("160")
    );
}

#[tokio::test]
async fn losing_an_unsent_reservation_can_preserve_the_cap() {
    let model = mutate(
        "next_amount_a",
        json!({"if":[
            {"and":[{"ref":"crash"},{"not":{"ref":"issued_a"}}]},
            {"u64":0},{"ref":"record_a"}
        ]}),
    );
    check(&model, &["RSV-07"]).await;
    let run = history(&model);
    first_failure(&run, 9, "RSV-07", true);
    assert_eq!(
        run.steps[8].evaluation.outputs["next_amount_a"].as_deref(),
        Some("0")
    );
    assert_eq!(
        run.steps[15].evaluation.outputs["next_refunded"].as_deref(),
        Some("40")
    );
}

#[tokio::test]
async fn counting_disbursements_without_pending_requests_overbooks_the_payment() {
    let model = mutate("committed", json!({"ref":"refunded"}));
    check(&model, &["RSV-08", "RSV-11", "IND-STEP"]).await;
    let run = history(&model);
    first_failure(&run, 6, "RSV-08", false);
    // The first bad state already exceeds the cap. Continue raw replay only
    // to observe what the next dispatches do outside the inductive domain.
    assert_eq!(
        run.steps[10].evaluation.outputs["next_refunded"].as_deref(),
        Some("110")
    );
}
