//! Distinguish replayable histories from induction failures and incomplete exploration.

use parallax_engine::{
    policy::Outcome,
    system::induct,
    trace::{search::search, trace},
};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/refunds/spec.json");
const MODEL: &[u8] = include_bytes!("../../../examples/refunds/correct.json");
const DOUBLE: &[u8] = include_bytes!("../../../examples/refunds/double.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/refunds/system.json");

fn alphabet(requests: &[u64]) -> Vec<u8> {
    let events: Vec<_> = requests
        .iter()
        .map(|n| json!({"requested":n.to_string()}))
        .collect();
    serde_json::to_vec(&json!({"constants":{"paid":"100"},"events":events})).unwrap()
}

fn edit(raw: &[u8], path: &str, value: Value) -> Vec<u8> {
    let mut doc: Value = serde_json::from_slice(raw).unwrap();
    *doc.pointer_mut(path).unwrap() = value;
    serde_json::to_vec(&doc).unwrap()
}

#[test]
fn shortest_retry_uses_alphabet_order_and_replays_from_reset() {
    let choices = alphabet(&[60, 30, 20]);
    let shallow = search(SPEC, DOUBLE, SYSTEM, &choices, 1).unwrap();
    assert_eq!(shallow.status, "exhausted");
    assert_eq!(shallow.exit_code, 0);
    assert!(!shallow.release_authority);
    assert_eq!(shallow.histories_checked, 4);
    assert!(shallow.history.is_none() && shallow.trace.is_none());

    // 60 cannot be repeated with only 40 left. Both 30 and 20 can.
    let hit = search(SPEC, DOUBLE, SYSTEM, &choices, 3).unwrap();
    assert_eq!(hit.status, "found");
    assert_eq!(hit.exit_code, 0);
    assert!(!hit.release_authority);
    assert_eq!(hit.depth, 3);
    assert_eq!(hit.alphabet_size, 3);
    assert_eq!(hit.histories_planned, 1 + 3 + 9 + 27);
    assert_eq!(hit.histories_checked, 1 + 3 + 5);
    let history = hit.history.unwrap();
    assert_eq!(
        history,
        serde_json::from_slice::<Value>(&alphabet(&[30, 30])).unwrap()
    );
    let again = trace(SPEC, DOUBLE, SYSTEM, &serde_json::to_vec(&history).unwrap()).unwrap();
    assert_eq!(again.steps[1].violated, ["REF-05"]);
    assert_eq!(
        serde_json::to_value(hit.trace.unwrap()).unwrap(),
        json!(again)
    );
}

#[test]
fn bounds_include_reset_and_are_checked_before_any_early_exit() {
    let one = alphabet(&[10]);
    let two = alphabet(&[10, 20]);
    let at_limit = search(SPEC, MODEL, SYSTEM, &one, 16).unwrap();
    assert_eq!(at_limit.status, "exhausted");
    assert_eq!(at_limit.histories_checked, 17);
    assert!(search(SPEC, MODEL, SYSTEM, &one, 17).is_err());
    assert!(search(SPEC, MODEL, SYSTEM, &one, usize::MAX).is_err());
    assert!(search(SPEC, MODEL, SYSTEM, &alphabet(&[]), 0).is_err());
    let numbers: Vec<_> = (0..17).collect();
    assert!(search(SPEC, MODEL, SYSTEM, &alphabet(&numbers[..16]), 1).is_ok());
    assert!(search(SPEC, MODEL, SYSTEM, &alphabet(&numbers), 1).is_err());

    let broken = edit(MODEL, "/bindings/0/value", json!({"u64":0}));
    for depth in [0, 11] {
        let reset = search(SPEC, &broken, SYSTEM, &two, depth).unwrap();
        assert_eq!(reset.status, "found");
        assert_eq!(reset.histories_checked, 1);
        assert_eq!(reset.history.unwrap()["events"], json!([]));
        let replay = reset.trace.unwrap();
        assert_eq!(replay.initial_invariant, Some(false));
        assert!(replay.steps.is_empty());
    }
    // Two choices through depth 11 yield 4,095 histories. Depth 12 yields 8,191.
    assert!(search(SPEC, &broken, SYSTEM, &two, 12).is_err());
}

#[test]
fn validate_all_events_even_if_reset_already_fails() {
    let broken = edit(MODEL, "/bindings/0/value", json!({"u64":0}));
    for invalid in [
        r#"{"constants":{"paid":"1","paid":"2"},"events":[{"requested":"1"}]}"#,
        r#"{"constants":{"paid":"1"},"events":[{"requested":"1","requested":"2"}]}"#,
        r#"{"constants":{"paid":"1"},"events":[{"requested":"1"},{"requested":"18446744073709551616"}]}"#,
        r#"{"constants":{"paid":"1"},"events":[{"requested":"1"},{"requested":"1","balance":"2"}]}"#,
        r#"{"constants":{"paid":"1"},"events":[{"requested":"1"},{}]}"#,
    ] {
        for depth in [0, 2] {
            assert!(
                search(SPEC, &broken, SYSTEM, invalid.as_bytes(), depth).is_err(),
                "{invalid}"
            );
        }
    }
}

#[test]
fn post_invariant_alone_can_expose_a_reachable_failure() {
    let system = edit(SYSTEM, "/invariant", json!({"not":{"ref":"processed"}}));
    let hit = search(SPEC, MODEL, &system, &alphabet(&[0, 1]), 2).unwrap();
    assert_eq!(hit.status, "found");
    assert_eq!(hit.histories_checked, 3);
    let replay = hit.trace.unwrap();
    assert_eq!(replay.required_violations, 0);
    assert_eq!(replay.initial_invariant, Some(true));
    assert_eq!(replay.steps[0].post_invariant, Some(false));
}

#[test]
fn incomplete_observations_take_priority_over_violations() {
    let choices = alphabet(&[1]);
    let undefined = json!({"eq":[{"div":[{"ref":"paid"},0]},{"u64":0}]});
    let system = edit(SYSTEM, "/invariant", undefined.clone());
    let reset = search(SPEC, MODEL, &system, &choices, 1).unwrap();
    assert_eq!(reset.status, "incomplete");
    assert_eq!(reset.exit_code, 2);
    assert_eq!(reset.trace.unwrap().initial_invariant, None);

    let spec = edit(SPEC, "/requirements/1/when", undefined);
    let broken = edit(MODEL, "/bindings/9/value", json!({"bool":false}));
    let stopped = edit(
        MODEL,
        "/bindings/7/value",
        json!({"div":[{"ref":"paid"},0]}),
    );
    for (spec, model, stops) in [(spec.as_slice(), broken, false), (SPEC, stopped, true)] {
        let hit = search(spec, &model, SYSTEM, &choices, 2).unwrap();
        assert_eq!(hit.status, "incomplete");
        assert_eq!(hit.exit_code, 2);
        assert!(!hit.release_authority);
        assert_eq!(hit.histories_checked, 2);
        assert_eq!(hit.history.unwrap()["events"].as_array().unwrap().len(), 1);
        let replay = hit.trace.unwrap();
        assert!(replay.required_violations > 0);
        assert_eq!(replay.stopped_reason.is_some(), stops);
        assert_eq!(replay.unresolved_required, usize::from(!stops));
    }
}

#[tokio::test]
async fn refuted_induction_step_need_not_be_reachable() {
    // Zero is absorbing for either event. The proposed invariant also admits
    // one, where the increment event can escape to two.
    let spec = br#"{
        "version":1, "scope":"Synthetic counter",
        "inputs":[{"name":"x","type":"u64"},{"name":"tick","type":"bool"}],
        "outputs":[{"name":"initial_x","type":"u64"},{"name":"next_x","type":"u64"}],
        "requirements":[{"id":"RESET","revision":1,"required":true,"approved":false,
            "description":"Start at zero", "assert":{"eq":[{"ref":"initial_x"},{"u64":0}]}}]
    }"#;
    let model = br#"{"version":1,"bindings":[
        {"name":"initial_x","value":{"u64":0}},
        {"name":"next_x","value":{"if":[
            {"and":[{"ref":"tick"},{"eq":[{"ref":"x"},{"u64":1}]}]},
            {"u64":2},{"ref":"x"}]}}
    ]}"#;
    let system = br#"{"version":1,"revision":1,"approved":false,"state":["x"],
        "events":["tick"],"invariant":{"le":[{"ref":"x"},{"u64":1}]}}"#;
    let events = br#"{"constants":{},"events":[{"tick":"false"},{"tick":"true"}]}"#;
    let proof = induct(spec, model, system, 5000).await.unwrap();
    let step = &proof.report.results[2];
    assert_eq!(step.requirement.id, "IND-STEP");
    assert_eq!(step.outcome, Outcome::Refuted);
    assert_eq!(step.witness.as_ref().unwrap().inputs["x"], "1");

    let bounded = search(spec, model, system, events, 3).unwrap();
    assert_eq!(bounded.status, "exhausted");
    assert_eq!(bounded.histories_checked, 15);
    assert!(!bounded.release_authority);
    assert!(bounded.history.is_none() && bounded.trace.is_none());
}
