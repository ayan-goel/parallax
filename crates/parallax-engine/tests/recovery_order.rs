//! Independent history checks for one fixed credit and one durable provider key.

use parallax_engine::trace::trace;
use serde_json::json;

const SPEC: &[u8] = include_bytes!("../../../examples/recovery/spec.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/recovery/system.json");
const SAFE: &[u8] = include_bytes!("../../../examples/recovery/correct.json");
const UNSAFE: &[u8] = include_bytes!("../../../examples/recovery/unsafe.json");
const HISTORY: &[u8] = include_bytes!("../../../examples/recovery/history.json");

const PERSIST: u64 = 0;
const SEND: u64 = 1;
const COMPLETE: u64 = 2;
const CRASH: u64 = 3;

#[derive(Default)]
struct State {
    intent: bool,
    issued: bool,
    done: bool,
    ack: bool,
}

impl State {
    // Inspect the prefix itself, without reading any modeled state. A completion
    // needs an earlier send in the same uninterrupted stretch of execution.
    fn from_prefix(amount: u64, prefix: &[u64]) -> Self {
        let Some(start) = prefix.iter().position(|&a| a == PERSIST && amount > 0) else {
            return Self::default();
        };
        let active = &prefix[start + 1..];
        let mut stretches = active.split(|&a| a == CRASH);
        let done = stretches.clone().any(|run| {
            run.iter()
                .position(|&a| a == SEND)
                .is_some_and(|sent| run[sent + 1..].contains(&COMPLETE))
        });
        Self {
            intent: true,
            issued: active.contains(&SEND),
            done,
            ack: !done && stretches.next_back().unwrap().contains(&SEND),
        }
    }

    fn fields(&self) -> [(&'static str, bool); 4] {
        [
            ("intent", self.intent),
            ("issued", self.issued),
            ("done", self.done),
            ("ack", self.ack),
        ]
    }
}

fn check(amount: u64, actions: &[u64], history: &[u8], deduplicate: bool) -> Vec<u64> {
    let model = if deduplicate { SAFE } else { UNSAFE };
    let report = trace(SPEC, model, SYSTEM, history).unwrap();
    assert!(!report.release_authority);
    assert_eq!(report.stopped_reason, None);
    assert_eq!(report.initial_invariant, Some(true));
    assert_eq!(report.steps.len(), actions.len());
    let mut before = State::default();
    for (field, value) in before.fields() {
        assert_eq!(report.initial_state[field], value.to_string());
    }

    let mut credits = vec![];
    for (i, step) in report.steps.iter().enumerate() {
        let point = &step.evaluation;
        assert_eq!(point.inputs["action"], actions[i].to_string());
        assert_eq!(point.inputs["amount"], amount.to_string());
        let after = State::from_prefix(amount, &actions[..=i]);
        for (field, expected) in after.fields() {
            assert_eq!(
                point.outputs[&format!("next_{field}")],
                Some(expected.to_string()),
                "{field} at index {i} of {actions:?}"
            );
        }
        let sent = actions[i] == SEND && before.intent && !before.done;
        let paid = sent && (!deduplicate || !before.issued);
        let credit = if paid { amount } else { 0 };
        assert_eq!(
            point.outputs["credit"],
            Some(credit.to_string()),
            "{step:?}"
        );
        // The provider receipt stays true even when a retry moves money twice.
        assert_eq!(step.post_invariant, Some(true), "{step:?}");
        assert!(step.unresolved.is_empty());
        if paid && before.issued {
            assert_eq!(step.violated, ["REC-04"], "{step:?}");
        } else {
            assert!(step.violated.is_empty(), "{step:?}");
        }
        credits.push(credit);
        before = after;
    }
    credits
}

fn history(amount: u64, actions: &[u64]) -> Vec<u8> {
    let events: Vec<_> = actions
        .iter()
        .map(|a| json!({"action": a.to_string()}))
        .collect();
    let data = json!({"constants": {"amount": amount.to_string()}, "events": events});
    serde_json::to_vec(&data).unwrap()
}

#[test]
fn a_lost_acknowledgment_exposes_the_external_guarantee() {
    let actions = [PERSIST, SEND, CRASH, SEND, COMPLETE];
    assert_eq!(check(40, &actions, HISTORY, true), [0, 40, 0, 0, 0]);
    assert_eq!(check(40, &actions, HISTORY, false), [0, 40, 0, 40, 0]);
}

#[test]
fn every_five_action_ordering_including_repeated_interruptions() {
    // Check each prefix too. The finite alphabet excludes unknown action codes.
    for mut word in 0..4_u64.pow(5) {
        let actions: [u64; 5] = std::array::from_fn(|_| {
            let action = word % 4;
            word /= 4;
            action
        });
        let bytes = history(40, &actions);
        check(40, &actions, &bytes, true);
    }
}

#[test]
fn durable_receipt_survives_multiple_interrupted_recoveries() {
    let actions = [
        SEND,
        PERSIST,
        CRASH,
        SEND,
        CRASH,
        CRASH,
        COMPLETE,
        SEND,
        CRASH,
        SEND,
        PERSIST,
        u64::MAX,
        COMPLETE,
        CRASH,
        SEND,
    ];
    for amount in [0, 1, u64::MAX] {
        let bytes = history(amount, &actions);
        let total = |deduplicate| {
            check(amount, &actions, &bytes, deduplicate)
                .into_iter()
                .map(u128::from)
                .sum::<u128>()
        };
        assert_eq!(total(true), u128::from(amount));
        assert_eq!(total(false), 3 * u128::from(amount));
    }
}
