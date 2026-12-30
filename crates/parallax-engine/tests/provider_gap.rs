//! A durable intent cannot tell a restarted worker which side of a transfer
//! the crash occurred on. External credits are tracked separately from receipts.
use parallax_engine::{
    policy::Outcome,
    system::induct,
    trace::{search::search, trace, Trace},
};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/provider-gap/spec.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/provider-gap/system.json");
const SAFE: &[u8] = include_bytes!("../../../examples/provider-gap/reconcile.json");
const RETRY: &[u8] = include_bytes!("../../../examples/provider-gap/retry.json");
const SKIP: &[u8] = include_bytes!("../../../examples/provider-gap/skip.json");
const BEFORE: &[u8] = include_bytes!("../../../examples/provider-gap/before.json");
const AFTER: &[u8] = include_bytes!("../../../examples/provider-gap/after.json");
const ALPHABET: &[u8] = include_bytes!("../../../examples/provider-gap/alphabet.json");

#[tokio::test]
async fn check_the_protocol_and_both_blind_recovery_choices() {
    let spec: Value = serde_json::from_slice(SPEC).unwrap();
    let system: Value = serde_json::from_slice(SYSTEM).unwrap();
    assert_eq!(spec["definitions"][0]["value"], system["invariant"]);
    let mut ids: Vec<_> = (1..=8).map(|i| format!("GAP-{i:02}")).collect();
    ids.extend(["IND-BASE".into(), "IND-STEP".into()]);
    for (model, failures) in [
        (SAFE, vec![]),
        (RETRY, vec!["GAP-04"]),
        (SKIP, vec!["GAP-03", "IND-STEP"]),
    ] {
        let result = induct(SPEC, model, SYSTEM, 5000).await.unwrap();
        assert_eq!(result.exit_code, u8::from(!failures.is_empty()));
        assert_eq!(result.report.results.len(), ids.len());
        for (row, id) in result.report.results.iter().zip(&ids) {
            assert_eq!(&row.requirement.id, id);
            assert!(row.requirement.approved && row.requirement.required);
            assert_eq!(row.queries[0].status, "sat");
            let failed = failures.contains(&id.as_str());
            assert_eq!(
                row.outcome,
                if failed {
                    Outcome::Refuted
                } else {
                    Outcome::Proven
                },
                "{id}"
            );
            assert_eq!(row.witness.is_some(), failed);
        }
    }
}

fn replay(model: &[u8], history: &[u8]) -> Trace {
    let run = trace(SPEC, model, SYSTEM, history).unwrap();
    assert_eq!(run.steps.len(), run.events_requested);
    assert_eq!(run.unresolved_required, 0);
    run
}

fn at<'a>(run: &'a Trace, step: usize, field: &str) -> &'a str {
    run.steps[step - 1].evaluation.outputs[field]
        .as_deref()
        .unwrap()
}

fn credits(run: &Trace) -> u128 {
    (1..=run.steps.len())
        .map(|i| at(run, i, "credit").parse::<u128>().unwrap())
        .sum()
}

#[test]
fn the_same_local_state_requires_opposite_recovery_actions() {
    let before = replay(SAFE, BEFORE);
    let after = replay(SAFE, AFTER);
    assert_eq!(
        (before.required_violations, after.required_violations),
        (0, 0)
    );
    for name in ["next_prepared", "next_fresh", "next_ack", "next_receipt"] {
        assert_eq!(at(&before, 2, name), at(&after, 3, name));
    }
    assert_eq!(at(&before, 2, "next_posted"), "false");
    assert_eq!(at(&after, 3, "next_posted"), "true");
    assert_eq!(at(&before, 3, "credit"), "40");
    assert_eq!(at(&after, 4, "credit"), "0");
    assert_eq!((credits(&before), credits(&after)), (40, 40));
    let duplicate = replay(RETRY, AFTER);
    assert_eq!(duplicate.steps[3].violated, ["GAP-04"]);
    assert!(duplicate
        .steps
        .iter()
        .all(|s| s.post_invariant == Some(true)));
    assert_eq!(credits(&duplicate), 80);
    let missing = replay(SKIP, BEFORE);
    assert_eq!(missing.steps[2].violated, ["GAP-03"]);
    assert_eq!(missing.steps[2].post_invariant, Some(false));
    assert_eq!(credits(&missing), 0);
    // The final step is outside the admitted invariant after the false acknowledgement.
    assert_eq!(at(&missing, 4, "next_receipt"), "true");
    assert_eq!(at(&missing, 4, "next_posted"), "false");
}

#[test]
fn both_errors_have_minimal_reproductions_over_the_supplied_alphabet() {
    for (model, history, length, id) in [(RETRY, AFTER, 4, "GAP-04"), (SKIP, BEFORE, 3, "GAP-03")] {
        let found = search(SPEC, model, SYSTEM, ALPHABET, 4).unwrap();
        assert_eq!(found.status, "found");
        assert!(!found.release_authority);
        let mut expected: Value = serde_json::from_slice(history).unwrap();
        expected["events"].as_array_mut().unwrap().truncate(length);
        assert_eq!(found.history.as_ref(), Some(&expected));
        let run = replay(model, &serde_json::to_vec(&expected).unwrap());
        assert_eq!(run.steps.last().unwrap().violated, [id]);
        let shorter = search(SPEC, model, SYSTEM, ALPHABET, length - 1).unwrap();
        assert_eq!(shorter.status, "exhausted");
    }
    let safe = search(SPEC, SAFE, SYSTEM, ALPHABET, 5).unwrap();
    assert_eq!(safe.status, "exhausted");
    assert_eq!(safe.histories_checked, 1365);
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Local {
    Empty,
    Prepared,
    Uncertain,
    Confirmed,
    Complete,
}

#[test]
fn compare_all_four_event_histories_with_a_separate_payment_journal() {
    use Local::*;
    for amount in [0u64, 1, 40, u64::MAX] {
        for word in 0..256 {
            // Every length-four word also checks its shorter prefixes. Append
            // one unknown action to exercise preservation from each final state.
            let mut actions: Vec<u64> = (0..4).map(|i| (word >> (2 * i)) & 3).collect();
            actions.push(u64::MAX);
            let events: Vec<_> = actions
                .iter()
                .map(|a| json!({"action":a.to_string()}))
                .collect();
            let history = json!({"constants":{"amount":amount.to_string()},"events":events});
            let run = replay(SAFE, &serde_json::to_vec(&history).unwrap());
            assert_eq!(run.required_violations, 0);
            let mut local = Empty;
            let mut total = 0u128;
            for (i, action) in actions.into_iter().enumerate() {
                let prior = total;
                match (action, local) {
                    (0, Empty) if amount != 0 => local = Prepared,
                    (1, Prepared | Uncertain) => {
                        if total == 0 {
                            total += u128::from(amount);
                        }
                        local = Confirmed;
                    }
                    (2, Confirmed) => local = Complete,
                    (3, Prepared | Confirmed) => local = Uncertain,
                    _ => {}
                }
                assert_eq!(at(&run, i + 1, "credit"), (total - prior).to_string());
                assert_eq!(run.steps[i].post_invariant, Some(true));
                for (key, flag) in [
                    ("next_prepared", local != Empty),
                    ("next_fresh", local == Prepared),
                    ("next_posted", total > 0),
                    ("next_ack", local == Confirmed),
                    ("next_receipt", local == Complete),
                ] {
                    assert_eq!(at(&run, i + 1, key), flag.to_string());
                }
            }
        }
    }
}
