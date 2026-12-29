use parallax_engine::trace::trace;
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/refunds/spec.json");
const CORRECT: &[u8] = include_bytes!("../../../examples/refunds/correct.json");
const DOUBLE: &[u8] = include_bytes!("../../../examples/refunds/double.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/refunds/system.json");
const HISTORY: &[u8] = include_bytes!("../../../examples/refunds/history.json");

#[test]
fn real_retries_conserve_money_but_can_violate_idempotency() {
    for (bytes, credited, violations) in [(CORRECT, "0", 0), (DOUBLE, "30", 1)] {
        let report = trace(SPEC, bytes, SYSTEM, HISTORY).unwrap();
        assert_eq!(report.target, "finite_trace");
        assert!(!report.release_authority);
        assert_eq!(report.initial_state["balance"], "100");
        assert_eq!(report.initial_invariant, Some(true));
        assert_eq!(report.steps.len(), 2);
        assert_eq!(report.required_violations, violations);
        assert_eq!(report.unresolved_required, 0);
        assert_eq!(
            report.steps[0].evaluation.outputs["credit"].as_deref(),
            Some("30")
        );
        let retry = &report.steps[1];
        assert_eq!(retry.index, 2);
        assert_eq!(retry.evaluation.inputs["processed"], "true");
        assert_eq!(retry.evaluation.inputs["balance"], "70");
        assert_eq!(
            retry.evaluation.outputs["credit"].as_deref(),
            Some(credited)
        );
        assert_eq!(retry.post_invariant, Some(true));
        if violations > 0 {
            assert_eq!(retry.violated, vec!["REF-05"]);
        }
        let again = trace(SPEC, bytes, SYSTEM, HISTORY).unwrap();
        assert_eq!(
            serde_json::to_vec(&report).unwrap(),
            serde_json::to_vec(&again).unwrap()
        );
    }
}

#[test]
fn reject_state_overrides_unknown_missing_and_ambiguous_inputs() {
    for invalid in [
        json!({"constants":{"paid":"100","processed":"true"},"events":[]}),
        json!({"constants":{"paid":"100"},"events":[{"requested":"30","paid":"200"}]}),
        json!({"constants":{"paid":"100"},"events":[{"requested":"30","balance":"30"}]}),
        json!({"constants":{"paid":"100"},"events":[{"requested":"30","extra":"1"}]}),
        json!({"constants":{},"events":[]}),
        json!({"constants":{"paid":"100"},"events":[{}]}),
        json!({"constants":{"paid":"100"},"events":[{"requested":30}]}),
        json!({"constants":{"paid":"100"},"events":[{"requested":"18446744073709551616"}]}),
        json!({"constants":{"paid":"100"},"events":vec![json!({"requested":"1"});257]}),
    ] {
        assert!(trace(
            SPEC,
            CORRECT,
            SYSTEM,
            &serde_json::to_vec(&invalid).unwrap()
        )
        .is_err());
    }
    assert!(trace(
        SPEC,
        CORRECT,
        SYSTEM,
        br#"{"constants":{"paid":"1","paid":"2"},"events":[]}"#
    )
    .is_err());
}

#[test]
fn empty_history_reports_reset_without_fabricated_event() {
    let report = trace(
        SPEC,
        CORRECT,
        SYSTEM,
        br#"{"constants":{"paid":"0"},"events":[]}"#,
    )
    .unwrap();
    assert!(report.steps.is_empty());
    assert_eq!(report.initial_invariant, Some(true));
    assert_eq!(report.initial_state["processed"], "false");
}

#[test]
fn invalid_arithmetic_stops_with_evidence_and_undefined_guards_remain_open() {
    let mut model: Value = serde_json::from_slice(CORRECT).unwrap();
    let output = model["bindings"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|b| b["name"] == "next_balance")
        .unwrap();
    output["value"] = json!({"div":[{"ref":"balance"},0]});
    let mut spec: Value = serde_json::from_slice(SPEC).unwrap();
    spec["requirements"][0]["when"] = json!({"eq":[{"div":[{"ref":"paid"},0]},{"u64":0}]});
    let report = trace(
        &serde_json::to_vec(&spec).unwrap(),
        &serde_json::to_vec(&model).unwrap(),
        SYSTEM,
        HISTORY,
    )
    .unwrap();
    assert_eq!(report.events_requested, 2);
    assert_eq!(report.steps.len(), 1);
    assert!(report.stopped_reason.unwrap().contains("next_balance"));
    assert_eq!(report.steps[0].post_invariant, None);
    assert_eq!(report.steps[0].unresolved, vec!["REF-01"]);
    assert!(report.steps[0].violated.iter().any(|id| id == "REF-02"));
    assert_eq!(report.steps[0].evaluation.checks["REF-02"].assertion, None);
}

#[test]
fn false_invariant_remains_visible_even_when_checks_do_not_apply() {
    let mut model: Value = serde_json::from_slice(CORRECT).unwrap();
    let output = model["bindings"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|b| b["name"] == "next_processed")
        .unwrap();
    output["value"] = json!({"bool":false});
    let report = trace(SPEC, &serde_json::to_vec(&model).unwrap(), SYSTEM, HISTORY).unwrap();
    assert_eq!(report.steps[0].post_invariant, Some(false));
    assert_eq!(
        report.steps[1].evaluation.checks["REF-05"].when,
        Some(false)
    );
}
