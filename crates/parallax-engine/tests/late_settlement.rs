//! A timeout gives the worker no terminal outcome for the original transfer.
use parallax_engine::{
    policy::Outcome,
    system::induct,
    trace::{search::search, trace, Trace},
};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/late-settlement/spec.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/late-settlement/system.json");
const SAFE: &[u8] = include_bytes!("../../../examples/late-settlement/final.json");
const EARLY: &[u8] = include_bytes!("../../../examples/late-settlement/early.json");
const STALLED: &[u8] = include_bytes!("../../../examples/late-settlement/stalled.json");
const LATE: &[u8] = include_bytes!("../../../examples/late-settlement/late.json");
const DECLINED: &[u8] = include_bytes!("../../../examples/late-settlement/declined.json");
const ALPHABET: &[u8] = include_bytes!("../../../examples/late-settlement/alphabet.json");

#[tokio::test]
async fn a_late_settlement_and_a_final_decline_need_different_recovery_rules() {
    let spec: Value = serde_json::from_slice(SPEC).unwrap();
    let system: Value = serde_json::from_slice(SYSTEM).unwrap();
    assert_eq!(spec["definitions"][0]["value"], system["invariant"]);
    let mut ids: Vec<_> = (1..=11).map(|n| format!("LATE-{n:02}")).collect();
    ids.extend(["IND-BASE".into(), "IND-STEP".into()]);
    for (model, failures) in [
        (SAFE, vec![]),
        (EARLY, vec!["LATE-09", "LATE-10", "IND-STEP"]),
        (STALLED, vec!["LATE-06"]),
    ] {
        let result = induct(SPEC, model, SYSTEM, 5000).await.unwrap();
        assert_eq!(result.exit_code, u8::from(!failures.is_empty()));
        assert_eq!(result.report.results.len(), ids.len());
        for (row, id) in result.report.results.iter().zip(&ids) {
            assert_eq!(row.requirement.id, *id);
            assert!(row.requirement.approved && row.requirement.required);
            assert_eq!(row.queries[0].status, "sat");
            let fails = failures.contains(&id.as_str());
            assert_eq!(
                row.outcome,
                if fails {
                    Outcome::Refuted
                } else {
                    Outcome::Proven
                },
                "{id}"
            );
            assert_eq!(row.witness.is_some(), fails);
        }
    }
}

fn replay(model: &[u8], history: &[u8]) -> Trace {
    let run = trace(SPEC, model, SYSTEM, history).unwrap();
    assert_eq!(run.steps.len(), run.events_requested);
    assert_eq!(run.unresolved_required, 0);
    run
}

fn credits(trace: &Trace) -> Vec<u64> {
    trace
        .steps
        .iter()
        .map(|step| {
            step.evaluation.outputs["credit"]
                .as_deref()
                .unwrap()
                .parse()
                .unwrap()
        })
        .collect()
}

#[test]
fn both_issues_are_reachable_and_the_unsafe_retry_can_double_a_maximum_payment() {
    let late = replay(SAFE, LATE);
    let declined = replay(SAFE, DECLINED);
    assert_eq!(late.required_violations + declined.required_violations, 0);
    assert_eq!(credits(&late), [0, 0, 0, 0, 40]);
    assert_eq!(credits(&declined), [0, 0, 0, 0, 0, 0, 40, 0, 0]);
    let stalled = replay(STALLED, DECLINED);
    assert_eq!(stalled.steps[4].violated, ["LATE-06"]);
    assert_eq!(credits(&stalled), [0; 9]);
    for reversed in [false, true] {
        for amount in [40, u64::MAX] {
            let mut history: Value = serde_json::from_slice(LATE).unwrap();
            history["constants"]["amount"] = json!(amount.to_string());
            if reversed {
                history["events"].as_array_mut().unwrap().swap(3, 4);
            }
            let bytes = history.to_string();
            let broken = replay(EARLY, bytes.as_bytes());
            assert_eq!(broken.steps[2].violated, ["LATE-09", "LATE-10"]);
            assert_eq!(broken.steps[2].post_invariant, Some(false));
            // The subsequent payments are observations outside the admitted
            // domain. Widen before summing, even though each transfer fits u64.
            let total = |t: &Trace| credits(t).into_iter().map(u128::from).sum::<u128>();
            assert_eq!(total(&broken), u128::from(amount) * 2);
            assert_eq!(total(&replay(SAFE, bytes.as_bytes())), u128::from(amount));
        }
    }
}

#[test]
fn search_stops_at_the_unsafe_commitment_before_either_payment() {
    let found = search(SPEC, EARLY, SYSTEM, ALPHABET, 5).unwrap();
    assert_eq!(found.status, "found");
    let mut prefix: Value = serde_json::from_slice(LATE).unwrap();
    prefix["events"].as_array_mut().unwrap().truncate(3);
    assert_eq!(found.history, Some(prefix));
    assert_eq!(credits(&found.trace.unwrap()), [0, 0, 0]);
    let safe = search(SPEC, SAFE, SYSTEM, ALPHABET, 5).unwrap();
    assert_eq!(safe.status, "exhausted");
    assert_eq!(safe.histories_checked, 3906);
}

// A separate journal tracks submissions and terminal outcomes by attempt ID.
// Signed-off behavior is checked independently of the numeric state encoding.
#[derive(Default)]
struct Journal {
    submitted: [bool; 2],
    terminal: [Option<bool>; 2],
    timeout: bool,
}

impl Journal {
    fn apply(&mut self, action: u64, amount: u64) -> u64 {
        match action {
            0 if amount > 0 => self.submitted[0] = true,
            1 if self.submitted[0] && self.terminal[0].is_none() => self.timeout = true,
            4 if self.terminal[0] == Some(false) => self.submitted[1] = true,
            2 | 3 | 5 | 6 => {
                let id = usize::from(action >= 5);
                if self.submitted[id] && self.terminal[id].is_none() {
                    let pays = matches!(action, 2 | 5);
                    self.terminal[id] = Some(pays);
                    if pays {
                        return amount;
                    }
                }
            }
            _ => {}
        }
        0
    }

    fn status(&self, id: usize) -> &'static str {
        match self.terminal[id] {
            Some(false) => "3",
            Some(true) => "2",
            None if self.submitted[id] => "1",
            None => "0",
        }
    }
}

#[test]
fn check_finality_and_late_notifications_across_all_reachable_status_pairs() {
    // Reach each pending or final outcome with and without a prior timeout,
    // then try every pair of actions including unknown deliveries.
    let mut prefixes = vec![vec![]];
    for head in [vec![0], vec![0, 1]] {
        for tail in [
            vec![],
            vec![2],
            vec![3],
            vec![3, 4],
            vec![3, 4, 5],
            vec![3, 4, 6],
        ] {
            prefixes.push([head.clone(), tail].concat());
        }
    }
    let actions = [0u64, 1, 2, 3, 4, 5, 6, u64::MAX];
    for amount in [0, 1, 40, u64::MAX] {
        for prefix in &prefixes {
            for first in actions {
                for second in actions {
                    let steps = [prefix.as_slice(), &[first, second]].concat();
                    let events: Vec<_> = steps
                        .iter()
                        .map(|a| json!({"action":a.to_string()}))
                        .collect();
                    let history =
                        json!({"constants":{"amount":amount.to_string()},"events":events});
                    let run = replay(SAFE, history.to_string().as_bytes());
                    assert_eq!(run.required_violations, 0);
                    let mut journal = Journal::default();
                    let mut paid = 0u128;
                    for (step, action) in run.steps.iter().zip(steps) {
                        let expected = journal.apply(action, amount);
                        paid += u128::from(expected);
                        assert!(paid <= u128::from(amount));
                        let outputs = &step.evaluation.outputs;
                        assert_eq!(outputs["credit"].as_ref().unwrap(), &expected.to_string());
                        assert_eq!(outputs["next_primary"].as_deref(), Some(journal.status(0)));
                        assert_eq!(outputs["next_retry"].as_deref(), Some(journal.status(1)));
                        assert_eq!(
                            outputs["next_timed_out"].as_ref().unwrap(),
                            &journal.timeout.to_string()
                        );
                        assert_eq!(step.post_invariant, Some(true));
                    }
                }
            }
        }
    }
}
