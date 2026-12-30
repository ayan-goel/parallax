//! Compare reduction against independent enumeration on a small history.
use parallax_engine::trace::{reduce::reduce, trace};
use serde_json::{json, Value};

const SPEC:&[u8]=br#"{
  "version":1,"scope":"Synthetic transition markers",
  "inputs":[{"name":"x","type":"u64"},{"name":"event","type":"u64"}],
  "outputs":[{"name":"initial_x","type":"u64"},{"name":"next_x","type":"u64"}],
  "requirements":[{"id":"STOP","revision":1,"approved":false,"required":true,
    "description":"Four is the failure marker.","assert":{"not":{"eq":[{"ref":"event"},{"u64":4}]}}}]
}"#;
const SYSTEM: &[u8] =
    br#"{"version":1,"revision":1,"approved":false,"state":["x"],"events":["event"],
    "invariant":{"le":[{"ref":"x"},{"u64":10}]}}"#;
const MODEL: &[u8] = br#"{"version":1,"bindings":[{"name":"initial_x","value":{"u64":0}},
    {"name":"next_x","value":{"ref":"event"}}]}"#;

fn history(events: &[u64]) -> Vec<u8> {
    let rows: Vec<_> = events
        .iter()
        .map(|v| json!({"event":v.to_string()}))
        .collect();
    serde_json::to_vec(&json!({"constants":{},"events":rows})).unwrap()
}

#[test]
fn shortest_ordered_path_to_the_original_failure_matches_exhaustive_subsets() {
    let events = [0, 2, 0, 1, 2, 3, 1, 3, 4, 5];
    let result = reduce(SPEC, MODEL, SYSTEM, &history(&events)).unwrap();
    assert_eq!(result.kept_events, [2, 6, 9]);
    let mut best = usize::MAX;
    for mask in 0..256 {
        let positions: Vec<usize> = (0..8).filter(|i| mask & (1 << i) != 0).chain([8]).collect();
        let subsequence: Vec<u64> = positions.iter().map(|&i| events[i]).collect();
        let run = trace(SPEC, MODEL, SYSTEM, &history(&subsequence)).unwrap();
        if run
            .steps
            .iter()
            .zip(&positions)
            .all(|(step, i)| step.evaluation.inputs == result.original.steps[*i].evaluation.inputs)
        {
            best = best.min(run.steps.len());
        }
    }
    assert_eq!(result.kept_events.len(), best);
    assert_eq!(result.original.steps[8].evaluation.inputs["x"], "3");
    assert_eq!(result.reduced.unwrap().steps[2].evaluation.inputs["x"], "3");
}

#[test]
fn reset_and_post_invariant_failures_need_no_failed_claim() {
    let mut model: Value = serde_json::from_slice(MODEL).unwrap();
    model["bindings"][0]["value"] = json!({"u64":11});
    let broken = serde_json::to_vec(&model).unwrap();
    let reset = reduce(SPEC, &broken, SYSTEM, &history(&[0, 1, 2, 4])).unwrap();
    assert_eq!(reset.failure_event, Some(0));
    assert!(reset.kept_events.is_empty());
    assert_eq!(reset.history.unwrap()["events"], json!([]));
    assert_eq!(reset.reduced.unwrap().initial_invariant, Some(false));
    let bad = reduce(SPEC, MODEL, SYSTEM, &history(&[0, 0, 11, 4])).unwrap();
    assert_eq!(bad.failure_event, Some(3));
    assert_eq!(bad.kept_events, [3]);
    assert_eq!(bad.reduced.unwrap().steps[0].post_invariant, Some(false));
}

#[test]
fn incomplete_suffix_cannot_disappear_behind_an_earlier_violation() {
    let mut model: Value = serde_json::from_slice(MODEL).unwrap();
    model["bindings"][1]["value"] =
        json!({"if":[{"eq":[{"ref":"event"},{"u64":5}]},{"div":[{"u64":1},0]},{"ref":"event"}]});
    let result = reduce(
        SPEC,
        &serde_json::to_vec(&model).unwrap(),
        SYSTEM,
        &history(&[4, 5]),
    )
    .unwrap();
    assert_eq!(result.exit_code, 2);
    assert_eq!(result.status, "incomplete");
    assert_eq!(result.original.required_violations, 1);
    assert!(result.original.stopped_reason.is_some());
    assert!(result.reduced.is_none() && result.history.is_none());
    let invalid = br#"{"constants":{},"events":[{"event":"4"},{"event":"invalid"}]}"#;
    assert!(reduce(SPEC, MODEL, SYSTEM, invalid).is_err());
    assert!(reduce(SPEC, MODEL, SYSTEM, &history(&[1; 257])).is_err());
}
