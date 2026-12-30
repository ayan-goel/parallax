use parallax_engine::trace::compare::compare;
use serde_json::{json, Value};

const SPEC:&[u8]=br#"{
  "version":1,"scope":"Synthetic bounded state and observation",
  "inputs":[{"name":"x","type":"u64"},{"name":"event","type":"u64"}],
  "outputs":[{"name":"initial_x","type":"u64"},{"name":"next_x","type":"u64"},{"name":"seen","type":"u64"}],
  "requirements":[{"id":"MARK","revision":1,"approved":false,"required":true,
    "description":"The observer stays within range.","assert":{"le":[{"ref":"seen"},{"u64":5}]}}]
}"#;
const SYSTEM: &[u8] =
    br#"{"version":1,"revision":1,"approved":false,"state":["x"],"events":["event"],
    "invariant":{"le":[{"ref":"x"},{"u64":10}]}}"#;
const MODEL: &[u8] = br#"{"version":1,"bindings":[{"name":"initial_x","value":{"u64":0}},
    {"name":"next_x","value":{"ref":"event"}},{"name":"seen","value":{"ref":"x"}}]}"#;
const HISTORY: &[u8] = br#"{"constants":{},"events":[{"event":"1"},{"event":"2"},{"event":"3"}]}"#;

fn change(i: usize, expr: Value) -> Vec<u8> {
    let mut model: Value = serde_json::from_slice(MODEL).unwrap();
    model["bindings"][i]["value"] = expr;
    serde_json::to_vec(&model).unwrap()
}

#[test]
fn compare_resets_even_without_events_and_keep_the_later_observation() {
    let old = change(0, json!({"u64":11}));
    for log in [HISTORY, br#"{"constants":{},"events":[]}"#] {
        let result = compare(SPEC, &old, MODEL, SYSTEM, log).unwrap();
        assert_eq!(result.first_difference, Some(0));
        assert_eq!(result.first_output_changes["initial_x"].event, 0);
        assert_eq!(result.original_failure, Some(0));
        assert_eq!(result.replacement_failure, None);
        assert_eq!(result.status, "original_only_failed");
        if !result.original.steps.is_empty() {
            assert_eq!(result.first_output_changes["seen"].event, 1);
            assert_eq!(result.original.steps[0].violated, ["MARK"]);
        }
    }
}

#[test]
fn a_change_alone_is_neither_a_failure_nor_a_proof() {
    let other = change(1, json!({"u64":4}));
    let result = compare(SPEC, MODEL, &other, SYSTEM, HISTORY).unwrap();
    assert_eq!(result.status, "neither_failed");
    assert_eq!(result.first_difference, Some(1));
    assert_eq!(result.first_output_changes["seen"].event, 2);
    assert!(!result.release_authority);
}

#[test]
fn a_stopped_or_undefined_suffix_cannot_claim_an_improvement() {
    let partial = change(
        1,
        json!({"if":[{"eq":[{"ref":"event"},{"u64":2}]},{"div":[{"u64":1},0]},{"ref":"event"}]}),
    );
    let broken = change(2, json!({"u64":6}));
    let result = compare(SPEC, &broken, &partial, SYSTEM, HISTORY).unwrap();
    assert_eq!(result.exit_code, 2);
    assert_eq!(result.status, "incomplete");
    assert_eq!(result.original_failure, Some(1));
    assert_eq!(result.original.steps.len(), 3);
    assert_eq!(result.replacement.steps.len(), 2);
    assert_eq!(result.first_output_changes["next_x"].after, None);
    let mut spec: Value = serde_json::from_slice(SPEC).unwrap();
    spec["requirements"][0]["when"] = json!({"eq":[{"div":[{"ref":"x"},0]},{"u64":1}]});
    let result = compare(spec.to_string().as_bytes(), MODEL, MODEL, SYSTEM, HISTORY).unwrap();
    assert_eq!(result.exit_code, 2);
    assert_eq!(result.original.unresolved_required, 3);
    assert!(result.first_output_changes.is_empty());
}

#[test]
fn invalid_replacements_and_event_overrides_are_never_compared() {
    assert!(compare(SPEC, MODEL, b"{}", SYSTEM, HISTORY).is_err());
    let invalid = br#"{"constants":{},"events":[{"event":"1","x":"9"}]}"#;
    assert!(compare(SPEC, MODEL, MODEL, SYSTEM, invalid).is_err());
}
