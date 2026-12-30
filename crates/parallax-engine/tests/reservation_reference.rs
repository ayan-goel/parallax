//! Reconstruct the two-key ledger from event prefixes without reading modeled state.

use parallax_engine::trace::trace;
use serde_json::json;
use std::collections::BTreeMap;

const SPEC: &[u8] = include_bytes!("../../../examples/reservations/spec.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/reservations/system.json");
const MODEL: &[u8] = include_bytes!("../../../examples/reservations/correct.json");
const HISTORY: &[u8] = include_bytes!("../../../examples/reservations/history.json");

const SETTLE: u64 = 0;
const RESERVE: u64 = 1;
const SEND: u64 = 2;
const COMPLETE: u64 = 3;
const CRASH: u64 = 4;
const A: bool = false;
const B: bool = true;

type Fields = BTreeMap<String, String>;

#[derive(Debug, Clone, Copy)]
struct Event {
    action: u64,
    key_b: bool,
    requested: u64,
}

fn event(action: u64, key_b: bool, requested: u64) -> Event {
    Event {
        action,
        key_b,
        requested,
    }
}

impl Event {
    fn fields(self) -> Fields {
        Fields::from([
            ("action".into(), self.action.to_string()),
            ("key_b".into(), self.key_b.to_string()),
            ("requested".into(), self.requested.to_string()),
        ])
    }
}

// Pick winning records in delivery order. An accepted reservation consumes
// capacity permanently, even if no send occurs. Ignore every later notice.
fn expected(paid: u64, prefix: &[Event]) -> (Fields, u128) {
    let settlement = prefix
        .iter()
        .position(|e| e.action == SETTLE && e.requested == paid && paid != 0);
    let mut accepted = Vec::<(usize, &Event)>::new();
    if let Some(start) = settlement {
        for (i, request) in prefix.iter().enumerate().skip(start + 1) {
            if request.action != RESERVE
                || request.requested == 0
                || accepted.iter().any(|(_, e)| e.key_b == request.key_b)
            {
                continue;
            }
            let reserved: u128 = accepted.iter().map(|(_, e)| u128::from(e.requested)).sum();
            if reserved + u128::from(request.requested) <= u128::from(paid) {
                accepted.push((i, request));
            }
        }
    }

    let mut fields = Fields::from([("settled".into(), settlement.is_some().to_string())]);
    let mut refunded = 0u128;
    for (key_b, label) in [(A, "a"), (B, "b")] {
        let (amount, active) = accepted
            .iter()
            .find(|(_, e)| e.key_b == key_b)
            .map_or((0, &prefix[..0]), |(i, e)| (e.requested, &prefix[i + 1..]));

        // A send in any uninterrupted interval leaves a durable provider
        // receipt. Completion needs a send in the same interval. A volatile
        // acknowledgement can only survive in the last interval.
        let sent = |e: &Event| e.action == SEND && e.key_b == key_b;
        let issued = active.iter().any(sent);
        let mut runs = active.split(|e| e.action == CRASH);
        let done = runs.clone().any(|run| {
            run.iter().position(sent).is_some_and(|i| {
                run[i + 1..]
                    .iter()
                    .any(|e| e.action == COMPLETE && e.key_b == key_b)
            })
        });
        let ack = !done && runs.next_back().unwrap().iter().any(sent);
        if issued {
            refunded += u128::from(amount);
        }
        fields.insert(format!("amount_{label}"), amount.to_string());
        fields.insert(format!("issued_{label}"), issued.to_string());
        fields.insert(format!("ack_{label}"), ack.to_string());
        fields.insert(format!("done_{label}"), done.to_string());
    }
    fields.insert("refunded".into(), refunded.to_string());
    (fields, refunded)
}

// Select the expected rule from journal effects. A crash is still a crash
// with no pending acknowledgements, and sending an already acknowledged key
// is still a dispatch, even when its state is unchanged.
fn action_rule(event: Event, before: &Fields, after: &Fields, credit: u64) -> &'static str {
    if event.action == CRASH {
        "RSV-07"
    } else if before["settled"] != after["settled"] {
        "RSV-02"
    } else if before["amount_a"] != after["amount_a"] || before["amount_b"] != after["amount_b"] {
        "RSV-03"
    } else if credit > 0 {
        "RSV-04"
    } else if event.action == SEND && after[if event.key_b { "ack_b" } else { "ack_a" }] == "true" {
        "RSV-05"
    } else if before["done_a"] != after["done_a"] || before["done_b"] != after["done_b"] {
        "RSV-06"
    } else {
        "RSV-08"
    }
}

fn check_bytes(paid: u64, events: &[Event], bytes: &[u8]) -> Vec<u64> {
    let report = trace(SPEC, MODEL, SYSTEM, bytes).unwrap();
    assert!(!report.release_authority);
    assert_eq!(report.stopped_reason, None);
    assert_eq!(report.steps.len(), events.len());
    assert_eq!(report.initial_invariant, Some(true));
    let (initial, mut total) = expected(paid, &[]);
    assert_eq!(report.initial_state, initial);
    let mut state = initial.clone();
    let mut credits = Vec::new();
    for (i, step) in report.steps.iter().enumerate() {
        let point = &step.evaluation;
        state.extend(events[i].fields());
        state.insert("paid".into(), paid.to_string());
        assert_eq!(point.inputs, state, "step {} of {events:?}", i + 1);

        let (next, refunded) = expected(paid, &events[..=i]);
        let credit = u64::try_from(refunded - total).unwrap();
        let selected = action_rule(events[i], &state, &next, credit);
        for id in [
            "RSV-02", "RSV-03", "RSV-04", "RSV-05", "RSV-06", "RSV-07", "RSV-08",
        ] {
            assert_eq!(
                point.checks[id].when,
                Some(selected == id),
                "{id} at step {} of {events:?}",
                i + 1
            );
        }
        let key_operation = matches!(events[i].action, RESERVE | SEND | COMPLETE);
        assert_eq!(point.checks["RSV-09"].when, Some(key_operation));
        for id in ["RSV-01", "RSV-10", "RSV-11", "RSV-12"] {
            assert_eq!(point.checks[id].when, Some(true), "{id} at step {}", i + 1);
        }
        credits.push(credit);
        let mut outputs = BTreeMap::from([("credit".to_string(), Some(credit.to_string()))]);
        for (phase, fields) in [("initial", &initial), ("next", &next)] {
            for (field, value) in fields {
                outputs.insert(format!("{phase}_{field}"), Some(value.clone()));
            }
        }
        assert_eq!(point.outputs, outputs, "step {} of {events:?}", i + 1);
        assert_eq!(step.post_invariant, Some(true));
        assert!(
            step.violated.is_empty() && step.unresolved.is_empty(),
            "{step:?}"
        );
        state = next;
        total = refunded;
    }
    credits
}

fn check(paid: u64, events: &[Event]) -> Vec<u64> {
    let deliveries: Vec<_> = events.iter().copied().map(Event::fields).collect();
    let history = json!({"constants":{"paid":paid.to_string()},"events":deliveries});
    check_bytes(paid, events, &serde_json::to_vec(&history).unwrap())
}

#[test]
fn worked_history_charges_only_the_first_send_of_each_winning_reservation() {
    let events = [
        event(RESERVE, A, 60),
        event(SETTLE, B, 99),
        event(SETTLE, A, 100),
        event(RESERVE, A, 60),
        event(SETTLE, B, 100),
        event(RESERVE, B, 50),
        event(RESERVE, B, 40),
        event(RESERVE, A, 30),
        event(CRASH, A, 0),
        event(SEND, A, 1),
        event(SEND, B, 0),
        event(CRASH, B, 0),
        event(SEND, A, 50),
        event(COMPLETE, A, 0),
        event(SEND, B, 0),
        event(COMPLETE, B, 0),
        event(RESERVE, A, 10),
        event(SEND, B, 0),
        event(SETTLE, A, 99),
    ];
    let mut credits = [0; 19];
    credits[9] = 60;
    credits[10] = 40;
    assert_eq!(check_bytes(100, &events, HISTORY), credits);
}

#[test]
fn reserve_the_last_cent_after_rejection_and_lose_both_acknowledgements() {
    for paid in [0, 1, 2, 100, u64::MAX - 1, u64::MAX] {
        for first in [A, B] {
            let other = !first;
            let partial = paid.saturating_sub(1);
            let events = [
                event(SETTLE, other, paid ^ 1),
                event(RESERVE, first, 1),
                event(SETTLE, first, paid),
                event(RESERVE, first, 0),
                event(RESERVE, first, partial),
                event(RESERVE, other, u64::MAX),
                event(RESERVE, other, 2),
                event(RESERVE, other, 1),
                event(CRASH, other, 0),
                event(SEND, first, 0),
                event(SEND, other, u64::MAX),
                event(u64::MAX, first, paid),
                event(CRASH, first, 0),
                event(COMPLETE, other, 0),
                event(COMPLETE, first, 0),
                event(SETTLE, other, paid),
                event(RESERVE, other, paid),
                event(SEND, other, 0),
                event(COMPLETE, other, 0),
                event(SEND, first, 0),
                event(COMPLETE, first, 0),
                event(CRASH, other, 0),
            ];
            let mut credits = [0; 22];
            credits[9] = partial;
            credits[10] = u64::from(paid > 0);
            assert_eq!(check(paid, &events), credits);
        }
    }
}

#[test]
fn one_key_can_reserve_the_entire_payment_before_any_dispatch() {
    for paid in [1, 100, u64::MAX] {
        for first in [A, B] {
            let events = [
                event(SETTLE, first, paid),
                event(RESERVE, first, paid),
                event(RESERVE, !first, 1),
                event(SEND, !first, 1),
                event(SEND, first, 0),
                event(COMPLETE, first, 0),
                event(SETTLE, !first, paid),
                event(RESERVE, !first, paid),
                event(SEND, !first, 0),
                event(SEND, first, paid),
            ];
            assert_eq!(check(paid, &events), [0, 0, 0, 0, paid, 0, 0, 0, 0, 0]);
        }
    }
}

fn permutations(events: &mut [Event], index: usize, visit: &impl Fn(&[Event])) -> usize {
    if index == events.len() {
        visit(events);
        return 1;
    }
    let mut count = 0;
    for i in index..events.len() {
        events.swap(index, i);
        count += permutations(events, index + 1, visit);
        events.swap(index, i);
    }
    count
}

#[test]
fn settlement_and_conflicting_reservations_in_every_order() {
    let mut requests = [
        event(SETTLE, A, 3),
        event(RESERVE, A, 3),
        event(RESERVE, A, 1),
        event(RESERVE, B, 2),
        event(RESERVE, B, 1),
    ];
    let count = permutations(&mut requests, 0, &|order| {
        let mut events = order.to_vec();
        events.extend([event(SEND, A, 0), event(SEND, B, 0)]);
        check(3, &events);
    });
    assert_eq!(count, 120);
}

#[test]
fn interleavings_after_two_reservations_recover_without_a_second_credit() {
    let mut actions = [
        event(SEND, A, 0),
        event(SEND, B, 0),
        event(COMPLETE, A, 0),
        event(COMPLETE, B, 0),
        event(CRASH, B, 0),
        event(RESERVE, A, 5),
    ];
    let count = permutations(&mut actions, 0, &|order| {
        let mut events = vec![
            event(SETTLE, B, 10),
            event(RESERVE, A, 3),
            event(RESERVE, B, 7),
        ];
        events.extend_from_slice(order);
        events.extend([
            event(SEND, A, 7),
            event(COMPLETE, A, 0),
            event(SEND, B, 3),
            event(COMPLETE, B, 0),
        ]);
        assert_eq!(
            check(10, &events).into_iter().map(u128::from).sum::<u128>(),
            10
        );
    });
    assert_eq!(count, 720);
}
