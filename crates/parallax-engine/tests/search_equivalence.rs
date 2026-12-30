//! Compare shared search with independently recompiled trace calls in word order.
use parallax_engine::trace::{search::search, trace};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/refunds/spec.json");
const MODEL: &[u8] = include_bytes!("../../../examples/refunds/correct.json");
const DOUBLE: &[u8] = include_bytes!("../../../examples/refunds/double.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/refunds/system.json");

fn alphabet() -> Value {
    json!({
        "constants":{"paid":"00100"},
        "events":[{"requested":"60"},{"requested":"0030"},{"requested":"0030"}]
    })
}

fn compare(spec: &[u8], model: &[u8], system: &[u8], alphabet: Value, depth: usize) {
    let bytes = serde_json::to_vec(&alphabet).unwrap();
    let actual = search(spec, model, system, &bytes, depth).unwrap();
    let choices = alphabet["events"].as_array().unwrap();
    let planned: usize = (0..=depth).map(|n| choices.len().pow(n as u32)).sum();
    assert_eq!(actual.histories_planned, planned);
    let mut count = 0;
    // The reference keeps a small frontier instead of decoding ordinals.
    let mut words = vec![Vec::<&Value>::new()];
    for n in 0..=depth {
        let mut next = Vec::new();
        for word in words {
            let history = json!({"events":word,"constants":alphabet["constants"]});
            let raw = serde_json::to_vec(&history).unwrap();
            let replay = trace(spec, model, system, &raw).unwrap();
            count += 1;
            let unfinished = replay.stopped_reason.is_some()
                || replay.initial_invariant.is_none()
                || replay.unresolved_required > 0
                || replay.steps.iter().any(|s| s.post_invariant.is_none());
            let failed = replay.required_violations > 0
                || replay.initial_invariant == Some(false)
                || replay.steps.iter().any(|s| s.post_invariant == Some(false));
            if unfinished || failed {
                assert_eq!(
                    actual.status,
                    if unfinished { "incomplete" } else { "found" }
                );
                assert_eq!(actual.exit_code, if unfinished { 2 } else { 0 });
                assert_eq!(actual.histories_checked, count);
                assert_eq!(actual.history.as_ref(), Some(&history));
                assert_eq!(json!(actual.trace), json!(replay));
                return;
            }
            if n < depth {
                for event in choices {
                    let mut extended = word.clone();
                    extended.push(event);
                    next.push(extended);
                }
            }
        }
        words = next;
    }
    assert_eq!(actual.status, "exhausted");
    assert_eq!(actual.histories_checked, count);
    assert_eq!(actual.exit_code, 0);
    assert!(actual.history.is_none() && actual.trace.is_none());
}

#[test]
fn reset_every_word_and_preserve_duplicate_choices_and_exact_history_bytes() {
    compare(SPEC, MODEL, SYSTEM, alphabet(), 3);
    compare(SPEC, DOUBLE, SYSTEM, alphabet(), 3);
    compare(
        include_bytes!("../../../examples/interleaving/spec.json"),
        include_bytes!("../../../examples/interleaving/stale.json"),
        include_bytes!("../../../examples/interleaving/system.json"),
        serde_json::from_slice(include_bytes!(
            "../../../examples/interleaving/conflict.json"
        ))
        .unwrap(),
        4,
    );
}

#[test]
fn first_unresolved_reset_guard_and_successor_match_recompilation() {
    let mut spec: Value = serde_json::from_slice(SPEC).unwrap();
    let mut model: Value = serde_json::from_slice(MODEL).unwrap();
    let mut system: Value = serde_json::from_slice(SYSTEM).unwrap();
    let undefined = json!({"div":[{"ref":"paid"},0]});
    system["invariant"] = json!({"eq":[undefined,{"ref":"paid"}]});
    compare(
        SPEC,
        MODEL,
        &serde_json::to_vec(&system).unwrap(),
        alphabet(),
        2,
    );
    // A valid reset can still lead to an undefined post-state predicate.
    spec["requirements"][1]["when"] = system["invariant"].clone();
    system["invariant"] = json!({"if":[{"ref":"processed"},system["invariant"],{"bool":true}]});
    compare(
        SPEC,
        MODEL,
        &serde_json::to_vec(&system).unwrap(),
        alphabet(),
        2,
    );
    compare(
        &serde_json::to_vec(&spec).unwrap(),
        MODEL,
        SYSTEM,
        alphabet(),
        2,
    );
    model["bindings"][7]["value"] = undefined;
    compare(
        SPEC,
        &serde_json::to_vec(&model).unwrap(),
        SYSTEM,
        alphabet(),
        2,
    );
}

#[test]
fn repeated_valid_choice_can_still_exceed_the_history_byte_limit() {
    // Leading zeroes are valid decimal input. The compact word is larger
    // than the alphabet even though the interpreted amount is still zero.
    let large = json!({"constants":{"paid":"100"},"events":[{"requested":"0".repeat(524288)}]});
    let bytes = serde_json::to_vec(&large).unwrap();
    assert!(search(SPEC, MODEL, SYSTEM, &bytes, 1).is_ok());
    assert_eq!(
        search(SPEC, MODEL, SYSTEM, &bytes, 2).unwrap_err(),
        "trace inputs may not exceed 1 MiB each"
    );
}

#[test]
fn enforce_observation_limit_again_for_longer_generated_words() {
    let mut spec: Value = serde_json::from_slice(SPEC).unwrap();
    let mut model: Value = serde_json::from_slice(MODEL).unwrap();
    let width: usize = ["inputs", "outputs", "requirements"]
        .iter()
        .map(|key| spec[*key].as_array().unwrap().len())
        .sum();
    // Width 2,049 fits 15 transitions but exceeds 32,768 cells at 16.
    for i in width..2049 {
        let name = format!("extra_{i}");
        spec["outputs"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name":name,"type":"u64"}));
        model["bindings"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name":name,"value":{"ref":"paid"}}));
    }
    let one = br#"{"constants":{"paid":"100"},"events":[{"requested":"0"}]}"#;
    let spec = serde_json::to_vec(&spec).unwrap();
    let model = serde_json::to_vec(&model).unwrap();
    assert_eq!(
        search(&spec, &model, SYSTEM, one, 16).unwrap_err(),
        "trace exceeds 256 events or 32768 input/output/check observations"
    );
}

#[test]
fn late_failure_and_undefined_successor_retain_every_exact_prefix_step() {
    // Search must backtrack to a shorter shared prefix several times before
    // reaching this four-event crash. An earlier sibling can leave different state.
    let spec = include_bytes!("../../../examples/provider-gap/spec.json");
    let system = include_bytes!("../../../examples/provider-gap/system.json");
    let model = include_bytes!("../../../examples/provider-gap/retry.json");
    let choices = json!({"constants":{"amount":"00040"},"events":[
        {"action":"3"},{"action":"1"},{"action":"0000"},{"action":"2"}
    ]});
    compare(spec, model, system, choices.clone(), 4);
    let mut edited: Value = serde_json::from_slice(model).unwrap();
    let row = edited["bindings"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|b| b["name"] == "next_posted")
        .unwrap();
    row["value"] = json!({"if":[{"and":[{"ref":"posted"},{"ref":"post"}]},
        {"eq":[{"div":[{"ref":"amount"},0]},{"u64":0}]},row["value"]]});
    compare(
        spec,
        &serde_json::to_vec(&edited).unwrap(),
        system,
        choices,
        4,
    );
}
