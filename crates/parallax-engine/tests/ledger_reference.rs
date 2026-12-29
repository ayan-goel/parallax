//! Compare finite two-key histories against a separate record of accepted requests.

use parallax_engine::trace::trace;
use serde_json::json;
use std::collections::BTreeMap;

const SPEC: &[u8] = include_bytes!("../../../examples/ledger/spec.json");
const MODEL: &[u8] = include_bytes!("../../../examples/ledger/correct.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/ledger/system.json");
const HISTORY: &[u8] = include_bytes!("../../../examples/ledger/history.json");

// Only retain successful requests. Derive both totals from the journal so an
// incorrect incremental balance update cannot propagate into the oracle.
#[derive(Default)]
struct Journal([Option<u64>; 2]);

impl Journal {
    fn total(&self) -> u128 {
        self.0.iter().flatten().copied().map(u128::from).sum()
    }

    fn request(&mut self, paid: u64, key_b: bool, amount: u64) -> u64 {
        let index = usize::from(key_b);
        if self.0[index].is_some()
            || amount == 0
            || self.total() + u128::from(amount) > u128::from(paid)
        {
            return 0;
        }
        self.0[index] = Some(amount);
        amount
    }

    fn state(&self, paid: u64) -> BTreeMap<String, String> {
        let [a, b] = self.0;
        BTreeMap::from([
            (
                "balance".into(),
                (u128::from(paid) - self.total()).to_string(),
            ),
            ("refunded".into(), self.total().to_string()),
            ("processed_a".into(), a.is_some().to_string()),
            ("processed_b".into(), b.is_some().to_string()),
            ("amount_a".into(), a.unwrap_or(0).to_string()),
            ("amount_b".into(), b.unwrap_or(0).to_string()),
        ])
    }
}

fn check(paid: u64, events: &[(bool, u64)]) {
    let requests: Vec<_> = events
        .iter()
        .map(|(key, amount)| json!({"key_b": key.to_string(), "requested": amount.to_string()}))
        .collect();
    let history = json!({"constants": {"paid": paid.to_string()}, "events": requests});
    check_bytes(paid, events, &serde_json::to_vec(&history).unwrap());
}

fn check_bytes(paid: u64, events: &[(bool, u64)], bytes: &[u8]) {
    let report = trace(SPEC, MODEL, SYSTEM, bytes).unwrap();
    assert!(!report.release_authority);
    assert_eq!(report.stopped_reason, None);
    assert_eq!(report.steps.len(), events.len());
    assert_eq!(report.initial_invariant, Some(true));
    let mut journal = Journal::default();
    assert_eq!(report.initial_state, journal.state(paid));

    for (step, &(key_b, requested)) in report.steps.iter().zip(events) {
        let point = &step.evaluation;
        assert_eq!(point.inputs["paid"], paid.to_string());
        assert_eq!(point.inputs["key_b"], key_b.to_string());
        assert_eq!(point.inputs["requested"], requested.to_string());
        for (name, expected) in journal.state(paid) {
            assert_eq!(point.inputs[&name], expected, "{name}: {step:?}");
        }
        let credit = journal.request(paid, key_b, requested);
        assert_eq!(
            point.outputs["credit"],
            Some(credit.to_string()),
            "{step:?}"
        );
        for (name, expected) in journal.state(paid) {
            assert_eq!(
                point.outputs[&format!("next_{name}")],
                Some(expected),
                "{name}: {step:?}"
            );
        }
        assert_eq!(step.post_invariant, Some(true), "{step:?}");
        assert!(
            step.violated.is_empty() && step.unresolved.is_empty(),
            "{step:?}"
        );
    }
}

#[test]
fn example_rejects_conflicts_and_accepts_a_corrected_request() {
    let events = [
        (false, 30),
        (false, 30),
        (false, 20),
        (true, 71),
        (true, 70),
        (true, 70),
        (false, 1),
    ];
    check_bytes(100, &events, HISTORY);
}

#[test]
fn either_key_can_spend_the_last_cent_after_invalid_requests() {
    for paid in [0, 1, 2, 100, u64::MAX - 1, u64::MAX] {
        for first in [false, true] {
            let other = !first;
            let partial = paid.saturating_sub(1);
            check(
                paid,
                &[
                    (first, 0),
                    (first, partial),
                    (first, partial),
                    (other, u64::MAX),
                    (other, 2),
                    (other, 1),
                    (first, paid),
                    (other, 1),
                ],
            );
            check(paid, &[(first, paid), (other, 1), (first, paid)]);
        }
    }
}

#[test]
fn every_three_request_ordering_for_a_two_cent_payment() {
    // Both keys, zero, both payable amounts and one cent over the original limit.
    let alphabet: Vec<_> = [false, true]
        .into_iter()
        .flat_map(|key| (0..=3).map(move |amount| (key, amount)))
        .collect();
    for &a in &alphabet {
        for &b in &alphabet {
            for &c in &alphabet {
                check(2, &[a, b, c]);
            }
        }
    }
}
