//! Keep symbolic refutations distinct from faults reproduced from reset.
use parallax_engine::{
    policy::Outcome,
    system::{induct, Induction},
    trace::{trace, Trace},
};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/ledger/spec.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/ledger/system.json");
const MODEL: &[u8] = include_bytes!("../../../examples/ledger/correct.json");

async fn check(model: &[u8]) -> Induction {
    let run = induct(SPEC, model, SYSTEM, 5000).await.unwrap();
    assert_eq!(run.exit_code, u8::from(model != MODEL));
    let ids = [
        "LED-01", "LED-02", "LED-03", "LED-04", "LED-05", "LED-06", "LED-07", "LED-08", "IND-BASE",
        "IND-STEP",
    ];
    assert_eq!(run.report.results.len(), ids.len());
    for (result, id) in run.report.results.iter().zip(ids) {
        assert_eq!(result.requirement.id, id);
        assert!(result.requirement.required && result.requirement.approved);
        assert!(
            matches!(result.outcome, Outcome::Proven | Outcome::Refuted),
            "{id}: {:?}, {:?}, {:?}",
            result.outcome,
            result.reason,
            run.report.diagnostic
        );
        assert_eq!(result.queries[0].status, "sat", "{id}");
        assert_eq!(
            result.queries[1].status,
            if result.outcome == Outcome::Proven {
                "unsat"
            } else {
                "sat"
            }
        );
        assert_eq!(result.witness.is_some(), result.outcome == Outcome::Refuted);
    }
    run
}

#[tokio::test]
async fn every_claim_and_both_induction_obligations_are_proven() {
    for result in check(MODEL).await.report.results {
        assert_eq!(result.outcome, Outcome::Proven, "{}", result.requirement.id);
    }
}

// Change only the named implementation bindings. Never edit a claim or guard.
fn mutant(changes: &[(&str, Value)]) -> Vec<u8> {
    let mut model: Value = serde_json::from_slice(MODEL).unwrap();
    for (name, value) in changes {
        let binding = model["bindings"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|b| b["name"] == *name)
            .unwrap();
        assert_ne!(&binding["value"], value);
        binding["value"] = value.clone();
    }
    serde_json::to_vec(&model).unwrap()
}

async fn reproduce(
    model: Vec<u8>,
    paid: u64,
    events: &[(bool, u64)],
    id: &str,
    base: bool,
    step: bool,
) -> Trace {
    let run = check(&model).await;
    for (claim, refuted) in [(id, true), ("IND-BASE", base), ("IND-STEP", step)] {
        let result = run
            .report
            .results
            .iter()
            .find(|r| r.requirement.id == claim)
            .unwrap();
        assert_eq!(result.outcome == Outcome::Refuted, refuted, "{id}: {claim}");
    }
    let events: Vec<_> = events
        .iter()
        .map(|(key, amount)| {
            json!({
                "key_b": key.to_string(), "requested": amount.to_string()
            })
        })
        .collect();
    let history = json!({"constants":{"paid":paid.to_string()},"events":events});
    let replay = trace(SPEC, &model, SYSTEM, &serde_json::to_vec(&history).unwrap()).unwrap();
    assert_eq!(replay.initial_invariant, Some(!base));
    assert_eq!(replay.steps.len(), events.len());
    assert_eq!(replay.unresolved_required, 0);
    if let Some((last, prefix)) = replay.steps.split_last() {
        assert!(prefix
            .iter()
            .all(|s| s.violated.is_empty() && s.post_invariant == Some(true)));
        assert!(
            last.violated.iter().any(|v| v == id),
            "{id}: {:?}",
            last.violated
        );
    }
    replay
}

#[tokio::test]
async fn incorrect_reset() {
    let model = mutant(&[("initial_balance", json!({"u64":0}))]);
    let replay = reproduce(model, 100, &[], "LED-01", true, false).await;
    assert_eq!(replay.initial_state["balance"], "0");
}

#[tokio::test]
async fn repeated_credit_can_preserve_the_invariant() {
    // Bypass deduplication on A, tracking every credit in A's running total.
    let model = mutant(&[
        (
            "selected_processed",
            json!({"and":[{"ref":"key_b"},{"ref":"processed_b"}]}),
        ),
        (
            "next_amount_a",
            json!({"add":[{"ref":"amount_a"},{"if":[{"ref":"apply_a"},{"ref":"credit"},{"u64":0}]}]}),
        ),
    ]);
    let replay = reproduce(
        model,
        100,
        &[(false, 30), (false, 30)],
        "LED-05",
        false,
        false,
    )
    .await;
    let last = &replay.steps[1];
    assert_eq!(last.post_invariant, Some(true));
    assert_eq!(
        last.evaluation.outputs["next_amount_a"].as_deref(),
        Some("60")
    );
    assert_eq!(last.evaluation.outputs["credit"].as_deref(), Some("30"));
}

#[tokio::test]
async fn wrong_key_blocks_a_valid_second_credit() {
    let model = mutant(&[("selected_processed", json!({"ref":"processed_a"}))]);
    let replay = reproduce(
        model,
        100,
        &[(false, 40), (true, 60)],
        "LED-04",
        false,
        true,
    )
    .await;
    assert_eq!(
        replay.steps[1].evaluation.outputs["credit"].as_deref(),
        Some("0")
    );
}

#[tokio::test]
async fn crediting_a_clobbers_b() {
    let model = mutant(&[("next_processed_b", json!({"ref":"apply_b"}))]);
    let replay = reproduce(
        model,
        100,
        &[(true, 40), (false, 60)],
        "LED-07",
        false,
        true,
    )
    .await;
    assert_eq!(
        replay.steps[1].evaluation.outputs["next_processed_b"].as_deref(),
        Some("false")
    );
}

#[tokio::test]
async fn per_key_caps_cannot_replace_a_shared_limit() {
    // Compare with the original payment and silently clamp the remaining balance.
    let model = mutant(&[
        (
            "payable",
            json!({"and":[{"lt":[{"u64":0},{"ref":"requested"}]},{"le":[{"ref":"requested"},{"ref":"paid"}]}]}),
        ),
        (
            "next_balance",
            json!({"if":[{"lt":[{"ref":"balance"},{"ref":"credit"}]},{"u64":0},{"sub":[{"ref":"balance"},{"ref":"credit"}]}]}),
        ),
    ]);
    let replay = reproduce(
        model,
        100,
        &[(false, 60), (true, 60)],
        "LED-02",
        false,
        true,
    )
    .await;
    let last = &replay.steps[1];
    assert_eq!(last.post_invariant, Some(false));
    assert_eq!(
        last.evaluation.outputs["next_refunded"].as_deref(),
        Some("120")
    );
}

#[tokio::test]
async fn insufficient_funds_must_not_burn_the_key() {
    let model = mutant(&[(
        "next_processed_b",
        json!({"or":[{"ref":"processed_b"},{"ref":"key_b"}]}),
    )]);
    let replay = reproduce(
        model,
        100,
        &[(false, 60), (true, 41)],
        "LED-06",
        false,
        true,
    )
    .await;
    assert_eq!(
        replay.steps[1].evaluation.outputs["next_processed_b"].as_deref(),
        Some("true")
    );
}

#[tokio::test]
async fn overflowing_intermediate_stops_replay() {
    let model = mutant(&[(
        "next_refunded",
        json!({"add":[{"ref":"refunded"},{"sub":[{"add":[{"ref":"credit"},{"u64":1}]},{"u64":1}]}]}),
    )]);
    let replay = reproduce(model, u64::MAX, &[(true, u64::MAX)], "LED-08", false, true).await;
    assert!(replay.stopped_reason.unwrap().contains("next_refunded"));
    assert_eq!(replay.steps[0].post_invariant, None);
}

#[test]
fn transition_guards_use_the_inductive_domain() {
    let spec: Value = serde_json::from_slice(SPEC).unwrap();
    let system: Value = serde_json::from_slice(SYSTEM).unwrap();
    let predicate = spec["definitions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["name"] == "invariant")
        .unwrap();
    assert_eq!(predicate["value"], system["invariant"]);
}
