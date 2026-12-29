//! A receipt bit alone cannot establish the number of external transfers.
use parallax_engine::{policy::Outcome, system::induct, trace::trace};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/recovery/spec.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/recovery/system.json");
const MODEL: &[u8] = include_bytes!("../../../examples/recovery/correct.json");
const UNSAFE: &[u8] = include_bytes!("../../../examples/recovery/unsafe.json");

async fn verify(model: &[u8], faults: &[&str]) {
    let run = induct(SPEC, model, SYSTEM, 5000).await.unwrap();
    assert_eq!(run.exit_code, u8::from(!faults.is_empty()));
    let ids = [
        "REC-01", "REC-02", "REC-03", "REC-04", "REC-05", "REC-06", "REC-07", "REC-08", "IND-BASE",
        "IND-STEP",
    ];
    assert_eq!(run.report.results.len(), ids.len());
    for (result, id) in run.report.results.iter().zip(ids) {
        let fault = faults.contains(&id);
        assert_eq!(result.requirement.id, id);
        assert!(result.requirement.required && result.requirement.approved);
        assert_eq!(
            result.outcome,
            if fault {
                Outcome::Refuted
            } else {
                Outcome::Proven
            },
            "{id}"
        );
        assert_eq!(result.queries[0].status, "sat");
        assert_eq!(
            result.queries[1].status,
            if fault { "sat" } else { "unsat" }
        );
        assert_eq!(result.witness.is_some(), fault);
    }
}

#[tokio::test]
async fn receipt_state_can_hide_repeated_money_movement() {
    verify(MODEL, &[]).await;
    verify(UNSAFE, &["REC-04"]).await;
}

fn change(binding: &str, value: Value) -> Vec<u8> {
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

fn reproduce(model: &[u8], actions: &[u64], claim: &str, field: &str, value: &str) {
    let events: Vec<_> = actions
        .iter()
        .map(|a| json!({"action":a.to_string()}))
        .collect();
    let history = json!({"constants":{"amount":"40"},"events":events});
    let report = trace(SPEC, model, SYSTEM, &serde_json::to_vec(&history).unwrap()).unwrap();
    assert_eq!(report.stopped_reason, None);
    assert_eq!(report.initial_invariant, Some(true));
    assert_eq!(report.steps.len(), actions.len());
    let (last, prefix) = report.steps.split_last().unwrap();
    assert!(prefix
        .iter()
        .all(|s| s.violated.is_empty() && s.post_invariant == Some(true)));
    assert!(last.violated.iter().any(|v| v == claim));
    assert_eq!(last.evaluation.outputs[field].as_deref(), Some(value));
}

#[tokio::test]
async fn crash_cannot_erase_a_pending_request() {
    let model = change(
        "next_intent",
        json!({"if":[{"ref":"crash"},{"bool":false},{"or":[{"ref":"intent"},{"ref":"persist"}]}]}),
    );
    verify(&model, &["REC-06", "IND-STEP"]).await;
    reproduce(&model, &[0, 3], "REC-06", "next_intent", "false");
}

#[tokio::test]
async fn completion_cannot_overtake_payment() {
    let model = change(
        "complete",
        json!({"and":[{"eq":[{"ref":"action"},{"u64":2}]},{"ref":"intent"}]}),
    );
    verify(&model, &["REC-07", "IND-STEP"]).await;
    reproduce(&model, &[0, 2], "REC-07", "next_done", "true");
}

#[test]
fn both_providers_share_a_single_inductive_domain() {
    let spec: Value = serde_json::from_slice(SPEC).unwrap();
    let system: Value = serde_json::from_slice(SYSTEM).unwrap();
    let definition = spec["definitions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["name"] == "invariant")
        .unwrap();
    assert_eq!(definition["value"], system["invariant"]);
    assert_eq!(
        change(
            "credit",
            json!({"if":[{"ref":"send"},{"ref":"amount"},{"u64":0}]})
        ),
        serde_json::to_vec(&serde_json::from_slice::<Value>(UNSAFE).unwrap()).unwrap()
    );
}
