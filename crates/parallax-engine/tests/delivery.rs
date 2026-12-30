//! A local crash cannot retract a queued provider request or erase its receipt.
use parallax_engine::{
    policy::Outcome,
    system::induct,
    trace::{search::search, trace},
};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/delivery/spec.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/delivery/system.json");
const SAFE: &[u8] = include_bytes!("../../../examples/delivery/correct.json");
const DUPLICATE: &[u8] = include_bytes!("../../../examples/delivery/duplicate.json");
const REDIRECT: &[u8] = include_bytes!("../../../examples/delivery/redirect.json");
const WRONG_ACK: &[u8] = include_bytes!("../../../examples/delivery/wrong_ack.json");
const ALPHABET: &[u8] = include_bytes!("../../../examples/delivery/alphabet.json");
const HISTORY: &[u8] = include_bytes!("../../../examples/delivery/history.json");

#[tokio::test]
async fn each_fault_has_a_specific_refutation_with_feasible_guards() {
    let spec: Value = serde_json::from_slice(SPEC).unwrap();
    let system: Value = serde_json::from_slice(SYSTEM).unwrap();
    assert_eq!(spec["definitions"][0]["value"], system["invariant"]);
    let mut ids: Vec<_> = (1..=9).map(|n| format!("DLV-{n:02}")).collect();
    ids.extend(["IND-BASE".into(), "IND-STEP".into()]);
    for (model, failures) in [
        (SAFE, &[][..]),
        (DUPLICATE, &["DLV-05"][..]),
        (REDIRECT, &["DLV-03", "IND-STEP"][..]),
        (WRONG_ACK, &["DLV-06"][..]),
    ] {
        let result = induct(SPEC, model, SYSTEM, 5000).await.unwrap();
        assert_eq!(result.exit_code, u8::from(!failures.is_empty()));
        assert_eq!(result.report.results.len(), ids.len());
        for (entry, id) in result.report.results.iter().zip(&ids) {
            assert_eq!(&entry.requirement.id, id);
            assert!(entry.requirement.required && entry.requirement.approved);
            assert_eq!(entry.queries[0].status, "sat");
            let fails = failures.contains(&id.as_str());
            assert_eq!(
                entry.outcome,
                if fails {
                    Outcome::Refuted
                } else {
                    Outcome::Proven
                },
                "{id}"
            );
            assert_eq!(entry.witness.is_some(), fails);
        }
    }
}

#[test]
fn minimal_failures_are_reachable_from_reset() {
    let full = search(SPEC, SAFE, SYSTEM, ALPHABET, 5).unwrap();
    assert_eq!(full.status, "exhausted");
    assert_eq!(full.histories_checked, 1365);
    for (model, n, id) in [
        (DUPLICATE, 5, "DLV-05"),
        (REDIRECT, 2, "DLV-03"),
        (WRONG_ACK, 4, "DLV-06"),
    ] {
        let result = search(SPEC, model, SYSTEM, ALPHABET, 5).unwrap();
        assert_eq!(result.status, "found");
        assert!(!result.release_authority);
        let history = serde_json::to_vec(&result.history.unwrap()).unwrap();
        let run = trace(SPEC, model, SYSTEM, &history).unwrap();
        assert_eq!(run.steps.len(), n);
        assert!(run.steps[..n - 1]
            .iter()
            .all(|s| s.post_invariant == Some(true) && s.violated.is_empty()));
        assert_eq!(run.steps[n - 1].violated, [id]);
        assert_eq!(run.steps[n - 1].post_invariant, Some(id != "DLV-03"));
        assert_eq!(
            trace(SPEC, SAFE, SYSTEM, &history)
                .unwrap()
                .required_violations,
            0
        );
    }
}

#[test]
fn delayed_duplicate_after_completion_only_moves_money_in_the_mutant() {
    for (model, credits) in [(SAFE, vec![6]), (DUPLICATE, vec![6, 15])] {
        let run = trace(SPEC, model, SYSTEM, HISTORY).unwrap();
        assert_eq!(run.steps.len(), 17);
        assert!(run.steps.iter().all(|s| s.post_invariant == Some(true)));
        let out = |event: usize, key: &str| {
            run.steps[event - 1].evaluation.outputs[key]
                .as_deref()
                .unwrap()
        };
        let paid: Vec<_> = (1..=17).filter(|&i| out(i, "credit") != "0").collect();
        assert_eq!(paid, credits);
        assert_eq!(out(2, "next_ack"), "false");
        assert_eq!(out(5, "next_transit"), "60");
        assert_eq!(out(7, "next_ack"), "false");
        assert_eq!(out(9, "next_ack"), "true");
        assert_eq!(out(10, "next_ack"), "false");
        assert_eq!(out(11, "next_confirmed"), "0");
        assert_eq!(out(14, "next_confirmed"), "60");
        assert_eq!(out(14, "next_transit"), "60");
        assert_eq!(out(15, "next_transit"), "0");
        assert_eq!(out(17, "next_intent"), "60");
        assert_eq!(run.required_violations, credits.len() - 1);
    }
}

// Independent journal. Keep the amount once and track transport and provider
// state separately instead of using zero-valued copies of the durable amount.
#[derive(Default)]
struct Journal {
    intent: Option<u64>,
    queued: bool,
    issued: bool,
    ack: bool,
    completed: bool,
}

impl Journal {
    fn apply(&mut self, paid: u64, action: u64, payload: u64) -> u64 {
        match action {
            0 if (1..=paid).contains(&payload) => {
                self.intent.get_or_insert(payload);
            }
            1 if self.intent.is_some() && !self.completed => self.queued = true,
            2 if std::mem::take(&mut self.queued) && !self.issued => {
                self.issued = true;
                return self.intent.unwrap();
            }
            3 if self.issued && !self.completed && self.intent == Some(payload) => self.ack = true,
            4 if self.ack => {
                self.completed = true;
                self.ack = false;
            }
            5 => self.ack = false,
            _ => {}
        }
        0
    }
}

#[test]
fn move_the_crash_through_every_delivery_boundary() {
    for paid in [0, 1, 100, u64::MAX] {
        for amount in [0, 1, 60, u64::MAX] {
            let other = if amount == 1 { 2 } else { 1 };
            let schedule = [
                (0, amount),
                (3, amount),
                (4, 0),
                (0, other),
                (1, other),
                (2, 0),
                (3, other),
                (4, 0),
                (3, amount),
                (4, 0),
                (1, 0),
                (2, 0),
                (3, amount),
                (4, 0),
                (u64::MAX, other),
            ];
            for at in 0..=schedule.len() {
                let mut actions = schedule.to_vec();
                actions.insert(at, (5, amount));
                let events: Vec<_> = actions
                    .iter()
                    .map(|(a, p)| json!({"action":a.to_string(),"payload":p.to_string()}))
                    .collect();
                let input = json!({"constants":{"paid":paid.to_string()},"events":events});
                let run = trace(SPEC, SAFE, SYSTEM, &serde_json::to_vec(&input).unwrap()).unwrap();
                assert_eq!(run.steps.len(), actions.len());
                assert_eq!(run.required_violations, 0);
                assert_eq!(run.unresolved_required, 0);
                let mut journal = Journal::default();
                let mut total = 0u128;
                for ((a, p), step) in actions.into_iter().zip(run.steps) {
                    let credit = journal.apply(paid, a, p);
                    let amount = journal.intent.unwrap_or(0);
                    let outputs = step.evaluation.outputs;
                    let money = |key: &str| outputs[key].as_ref().unwrap().parse::<u64>().unwrap();
                    assert_eq!(step.post_invariant, Some(true));
                    assert_eq!(money("credit"), credit);
                    total += u128::from(money("credit"));
                    assert_eq!(money("next_intent"), amount);
                    for (key, active) in [
                        ("next_transit", journal.queued),
                        ("next_receipt", journal.issued),
                        ("next_confirmed", journal.completed),
                    ] {
                        assert_eq!(money(key), if active { amount } else { 0 });
                    }
                    assert_eq!(
                        outputs["next_ack"].as_ref().unwrap(),
                        &journal.ack.to_string()
                    );
                    assert_eq!(total, u128::from(money("next_receipt")));
                    assert!(total <= u128::from(paid));
                }
            }
        }
    }
}
