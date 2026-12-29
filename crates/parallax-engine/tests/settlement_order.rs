//! Recover expected credits from each delivery prefix independently of the modeled state.

use parallax_engine::trace::trace;
use serde_json::json;
use std::collections::BTreeMap;
use Event::{Settle, A, B};

const SPEC: &[u8] = include_bytes!("../../../examples/settlement/spec.json");
const MODEL: &[u8] = include_bytes!("../../../examples/settlement/correct.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/settlement/system.json");
const HISTORY: &[u8] = include_bytes!("../../../examples/settlement/history.json");

#[derive(Clone, Copy, Debug)]
enum Event {
    Settle(u64, bool),
    A(u64),
    B(u64),
}

type Fields = BTreeMap<String, String>;

impl Event {
    fn fields(self) -> Fields {
        let (settlement, key_b, amount) = match self {
            Settle(amount, bit) => (true, bit, amount),
            A(amount) => (false, false, amount),
            B(amount) => (false, true, amount),
        };
        Fields::from([
            ("settlement".into(), settlement.to_string()),
            ("key_b".into(), key_b.to_string()),
            ("requested".into(), amount.to_string()),
        ])
    }
}

// Locate the first valid settlement. Only requests delivered after that point
// can win a key. Later notifications cannot change the available funding.
fn expected(paid: u64, prefix: &[Event]) -> (Fields, u64) {
    let start = prefix
        .iter()
        .position(|e| matches!(*e, Settle(amount, _) if amount == paid && paid > 0));
    let mut amounts = [0_u64; 2];
    let mut funds = 0;
    if let Some(index) = start {
        funds = paid;
        for event in &prefix[index + 1..] {
            let (key, request) = match *event {
                Settle(..) => continue,
                A(amount) => (0, amount),
                B(amount) => (1, amount),
            };
            let total = u128::from(amounts[0]) + u128::from(amounts[1]) + u128::from(request);
            if amounts[key] == 0 && total <= u128::from(funds) {
                amounts[key] = request;
            }
        }
    }
    let [a, b] = amounts;
    let spent = a + b;
    let state = Fields::from([
        ("settled".into(), start.is_some().to_string()),
        ("balance".into(), (funds - spent).to_string()),
        ("refunded".into(), spent.to_string()),
        ("processed_a".into(), (a > 0).to_string()),
        ("processed_b".into(), (b > 0).to_string()),
        ("amount_a".into(), a.to_string()),
        ("amount_b".into(), b.to_string()),
    ]);
    (state, spent)
}

fn check_bytes(paid: u64, events: &[Event], bytes: &[u8]) -> Vec<u64> {
    let report = trace(SPEC, MODEL, SYSTEM, bytes).unwrap();
    assert!(!report.release_authority);
    assert_eq!(report.stopped_reason, None);
    assert_eq!(report.initial_state, expected(paid, &[]).0);
    assert_eq!(report.initial_invariant, Some(true));
    assert_eq!(report.steps.len(), events.len());
    let mut previous = 0;
    let mut credits = vec![];
    for (i, step) in report.steps.iter().enumerate() {
        let point = &step.evaluation;
        assert_eq!(point.inputs["paid"], paid.to_string());
        for (key, value) in events[i].fields() {
            assert_eq!(point.inputs[&key], value, "{key} in {events:?}");
        }
        let (state, spent) = expected(paid, &events[..=i]);
        for (name, value) in state {
            assert_eq!(
                point.outputs[&format!("next_{name}")],
                Some(value),
                "{name} at {i} in {events:?}"
            );
        }
        let credit = spent - previous;
        assert_eq!(
            point.outputs["credit"],
            Some(credit.to_string()),
            "{step:?}"
        );
        assert_eq!(step.post_invariant, Some(true));
        assert!(
            step.violated.is_empty() && step.unresolved.is_empty(),
            "{step:?}"
        );
        credits.push(credit);
        previous = spent;
    }
    credits
}

fn check(paid: u64, events: &[Event]) -> Vec<u64> {
    let requests: Vec<_> = events.iter().map(|e| e.fields()).collect();
    let history = json!({"constants": {"paid": paid.to_string()}, "events": requests});
    check_bytes(paid, events, &serde_json::to_vec(&history).unwrap())
}

#[test]
fn delayed_settlement_and_corrected_requests_in_the_example() {
    let events = [
        B(30),
        Settle(99, false),
        Settle(100, true),
        B(30),
        Settle(100, false),
        B(20),
        A(71),
        Settle(101, true),
        A(70),
        B(30),
        Settle(100, true),
    ];
    assert_eq!(
        check_bytes(100, &events, HISTORY),
        [0, 0, 0, 30, 0, 0, 0, 0, 70, 0, 0]
    );
}

#[test]
fn conflicting_requests_compete_for_the_remaining_funds_in_delivery_order() {
    let s = Settle(100, false);
    assert_eq!(check(100, &[s, A(60), B(50)]), [0, 60, 0]);
    assert_eq!(check(100, &[s, B(50), A(60)]), [0, 50, 0]);
    assert_eq!(check(100, &[A(60), s, B(50)]), [0, 0, 50]);
}

#[test]
fn all_orders_of_two_notifications_and_three_requests() {
    fn permutations(events: &mut [Event], index: usize) -> usize {
        if index == events.len() {
            check(100, events);
            return 1;
        }
        let mut count = 0;
        for i in index..events.len() {
            events.swap(i, index);
            count += permutations(events, index + 1);
            events.swap(i, index);
        }
        count
    }
    let mut events = [Settle(100, false), Settle(100, true), A(60), A(40), B(50)];
    assert_eq!(permutations(&mut events, 0), 120);
}

#[test]
fn settlement_requires_a_positive_match_and_never_replenishes_funds() {
    for paid in [0, 1, u64::MAX - 1, u64::MAX] {
        let events = [
            Settle(0, false),
            Settle(paid ^ 1, true),
            A(1),
            Settle(paid, true),
            A(0),
            A(paid.saturating_sub(1)),
            Settle(paid, false),
            B(u64::MAX),
            B(1),
            Settle(paid, true),
        ];
        check(paid, &events);
    }
}
