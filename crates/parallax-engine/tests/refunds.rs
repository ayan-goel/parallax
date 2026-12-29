//! Single-key refund safety via separately checked initialization and step obligations.

use parallax_engine::{
    eval::{evaluate, Evaluation},
    ir::{Model, Specification},
    policy::{Decision, Outcome},
    verify::verify,
};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/refunds/spec.json");
const CORRECT: &[u8] = include_bytes!("../../../examples/refunds/correct.json");
const DOUBLE: &[u8] = include_bytes!("../../../examples/refunds/double.json");

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct State {
    balance: u64,
    refunded: u64,
    processed: bool,
}

struct Machine {
    spec: Specification,
    model: Model,
}

impl Machine {
    fn load(bytes: &[u8]) -> Self {
        Self {
            spec: serde_json::from_slice(SPEC).unwrap(),
            model: serde_json::from_slice(bytes).unwrap(),
        }
    }

    fn initial(&self, paid: u64) -> State {
        // Start from the modeled reset outputs, even for the broken variant.
        // REF-01 quantifies over all possible values of the other inputs.
        let arbitrary = State {
            balance: 0,
            refunded: 0,
            processed: false,
        };
        let result = self.step(paid, arbitrary, 0);
        state(&result, "initial")
    }

    fn step(&self, paid: u64, s: State, requested: u64) -> Evaluation {
        evaluate(
            &self.spec,
            &self.model,
            &[
                ("paid".into(), paid.to_string()),
                ("balance".into(), s.balance.to_string()),
                ("refunded".into(), s.refunded.to_string()),
                ("processed".into(), s.processed.to_string()),
                ("requested".into(), requested.to_string()),
            ]
            .into(),
        )
        .unwrap()
    }
}

fn state(point: &Evaluation, prefix: &str) -> State {
    let get = |field: &str| {
        point.outputs[&format!("{prefix}_{field}")]
            .as_deref()
            .unwrap()
    };
    State {
        balance: get("balance").parse().unwrap(),
        refunded: get("refunded").parse().unwrap(),
        processed: get("processed").parse().unwrap(),
    }
}

fn credit(point: &Evaluation) -> u64 {
    point.outputs["credit"].as_deref().unwrap().parse().unwrap()
}

#[tokio::test]
async fn base_and_step_proofs_are_nonvacuous() {
    let report = verify(SPEC, CORRECT, 5000).await.unwrap();
    assert_eq!(report.decision, Decision::Pass);
    assert_eq!(report.results.len(), 7);
    for (i, r) in report.results.iter().enumerate() {
        assert_eq!(r.requirement.id, format!("REF-{:02}", i + 1));
        assert!(r.requirement.required && r.requirement.approved);
        assert_eq!(r.outcome, Outcome::Proven);
        assert_eq!(r.queries[0].status, "sat");
        assert_eq!(r.queries[1].status, "unsat");
    }
}

#[tokio::test]
async fn duplicate_witness_is_reachable_by_repeating_one_request() {
    let report = verify(SPEC, DOUBLE, 5000).await.unwrap();
    assert_eq!(report.decision, Decision::Fail);
    for finding in &report.results {
        let expected = if finding.requirement.id == "REF-05" {
            Outcome::Refuted
        } else {
            Outcome::Proven
        };
        assert_eq!(finding.outcome, expected);
    }
    let witness = report.results[4].witness.as_ref().unwrap();
    let paid = witness.inputs["paid"].parse().unwrap();
    let requested = witness.inputs["requested"].parse().unwrap();
    assert!(requested > 0 && requested <= paid / 2);

    // A violation in an arbitrary inductive state could be unreachable.
    // Replay from reset and require the exact SAT input on the second event.
    let m = Machine::load(DOUBLE);
    let first = m.step(paid, m.initial(paid), requested);
    let second = m.step(paid, state(&first, "next"), requested);
    assert_eq!(second.inputs, witness.inputs);
    assert_eq!(second.outputs, witness.outputs);
    assert_eq!(credit(&first), requested);
    assert_eq!(credit(&second), requested);
    assert_eq!(state(&second, "next").refunded, 2 * requested);
    assert_eq!(second.checks["REF-05"].assertion, Some(false));
}

#[test]
fn repeated_events_match_the_first_valid_request_in_each_history() {
    let m = Machine::load(CORRECT);
    for paid in [0, 1, 2, 100, u64::MAX - 1, u64::MAX] {
        let reset = m.initial(paid);
        assert_eq!(
            reset,
            State {
                balance: paid,
                refunded: 0,
                processed: false
            }
        );
        let mut amounts = vec![0, 1, paid / 2, paid, paid.saturating_add(1), u64::MAX];
        amounts.sort_unstable();
        amounts.dedup();
        // The oracle searches event history independently of the transition's
        // processed flag. Exhaust all triples over each boundary alphabet.
        for &a in &amounts {
            for &b in &amounts {
                for &c in &amounts {
                    let mut current = reset;
                    let requests = [a, b, c];
                    let first = requests.iter().position(|&n| n != 0 && n <= paid);
                    for (i, &request) in requests.iter().enumerate() {
                        let point = m.step(paid, current, request);
                        let expected = first.filter(|&j| j <= i).map(|j| requests[j]);
                        let refunded = expected.unwrap_or_default();
                        current = state(&point, "next");
                        assert_eq!(
                            current,
                            State {
                                balance: paid - refunded,
                                refunded,
                                processed: expected.is_some()
                            }
                        );
                        assert_eq!(credit(&point), if first == Some(i) { request } else { 0 });
                        for check in point.checks.values() {
                            if check.when.unwrap() {
                                assert_eq!(check.assertion, Some(true));
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn concrete_partial_refund_distinguishes_replay_from_conservation() {
    for (bytes, second_credit) in [(CORRECT, 0), (DOUBLE, 30)] {
        let m = Machine::load(bytes);
        let first = m.step(100, m.initial(100), 30);
        assert_eq!(credit(&first), 30);
        let second = m.step(100, state(&first, "next"), 30);
        assert_eq!(credit(&second), second_credit);
        let s = state(&second, "next");
        assert_eq!(s.refunded, 30 + second_credit);
        assert_eq!(s.balance + s.refunded, 100);
    }
}

#[tokio::test]
async fn initialization_key_and_checked_arithmetic_mutations_are_detected() {
    for (name, value, id) in [
        ("initial_processed", json!({"bool":true}), "REF-01"),
        ("next_processed", json!({"bool":false}), "REF-02"),
        (
            "next_refunded",
            json!({"add":[{"ref":"refunded"},{"ref":"requested"}]}),
            "REF-07",
        ),
    ] {
        let mut model: Value = serde_json::from_slice(CORRECT).unwrap();
        let binding = model["bindings"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|b| b["name"] == name)
            .unwrap();
        binding["value"] = value;
        let report = verify(SPEC, &serde_json::to_vec(&model).unwrap(), 5000)
            .await
            .unwrap();
        assert_eq!(report.decision, Decision::Fail);
        let finding = report
            .results
            .iter()
            .find(|r| r.requirement.id == id)
            .unwrap();
        assert_eq!(finding.outcome, Outcome::Refuted);
        if id == "REF-07" {
            assert_eq!(
                finding.witness.as_ref().unwrap().outputs["next_refunded"],
                None
            );
        }
    }
}
