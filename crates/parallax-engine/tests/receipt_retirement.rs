//! A provider receipt must outlive both future sends and outstanding copies.
use parallax_engine::{
    eval::evaluate,
    policy::Outcome,
    system::induct,
    trace::{search::search, trace, Trace},
};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/receipt-retirement/spec.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/receipt-retirement/system.json");
const SAFE: &[u8] = include_bytes!("../../../examples/receipt-retirement/safe.json");
const CLOSED_ONLY: &[u8] = include_bytes!("../../../examples/receipt-retirement/closed-only.json");
const EMPTY_ONLY: &[u8] = include_bytes!("../../../examples/receipt-retirement/empty-only.json");
const BACKLOG: &[u8] = include_bytes!("../../../examples/receipt-retirement/backlog.json");
const OPEN: &[u8] = include_bytes!("../../../examples/receipt-retirement/open.json");
const ALPHABET: &[u8] = include_bytes!("../../../examples/receipt-retirement/alphabet.json");

#[tokio::test]
async fn losing_either_gate_breaks_the_receipt_rule_and_induction() {
    let spec: Value = serde_json::from_slice(SPEC).unwrap();
    let system: Value = serde_json::from_slice(SYSTEM).unwrap();
    assert_eq!(spec["definitions"][0]["value"], system["invariant"]);
    let mut ids: Vec<_> = (1..=9).map(|i| format!("RET-{i:02}")).collect();
    ids.extend(["IND-BASE".into(), "IND-STEP".into()]);
    for (model, wrong) in [(SAFE, false), (CLOSED_ONLY, true), (EMPTY_ONLY, true)] {
        let result = induct(SPEC, model, SYSTEM, 5000).await.unwrap();
        assert_eq!(result.exit_code, u8::from(wrong));
        assert_eq!(result.report.results.len(), ids.len());
        for (row, id) in result.report.results.iter().zip(&ids) {
            assert_eq!(row.requirement.id, *id);
            assert!(row.requirement.approved && row.requirement.required);
            assert_eq!(row.queries[0].status, "sat", "{id}");
            let fails = wrong && matches!(id.as_str(), "RET-05" | "IND-STEP");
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
    let result = trace(SPEC, model, SYSTEM, history).unwrap();
    assert_eq!(result.steps.len(), result.events_requested);
    assert_eq!(result.unresolved_required, 0);
    result
}

fn paid(run: &Trace) -> u128 {
    // A faulty model can emit twice the maximum refund. Accumulating the
    // observed credits in the same width would hide that second payment.
    run.steps
        .iter()
        .map(|step| {
            step.evaluation.outputs["credit"]
                .as_ref()
                .unwrap()
                .parse::<u128>()
                .unwrap()
        })
        .sum()
}

#[test]
fn distinguish_an_old_copy_from_a_new_retry_at_the_same_key() {
    for (history, unsafe_policy, other, first) in [
        (BACKLOG, CLOSED_ONLY, EMPTY_ONLY, 5),
        (OPEN, EMPTY_ONLY, CLOSED_ONLY, 3),
    ] {
        for amount in [1, 40, u64::MAX] {
            let mut input: Value = serde_json::from_slice(history).unwrap();
            input["constants"]["amount"] = json!(amount.to_string());
            let bytes = input.to_string();
            for model in [SAFE, other] {
                let run = replay(model, bytes.as_bytes());
                assert_eq!(run.required_violations, 0);
                assert_eq!(paid(&run), u128::from(amount));
                let last = &run.steps.last().unwrap().evaluation.outputs;
                assert_eq!(last["next_receipt"].as_deref(), Some("false"));
                assert_eq!(last["next_issued"].as_deref(), Some("true"));
            }
            let broken = replay(unsafe_policy, bytes.as_bytes());
            assert!(broken.steps[..first - 1]
                .iter()
                .all(|s| s.violated.is_empty() && s.post_invariant == Some(true)));
            assert_eq!(broken.steps[first - 1].violated, ["RET-05"]);
            assert_eq!(broken.steps[first - 1].post_invariant, Some(false));
            assert_eq!(
                broken.steps[first - 1].evaluation.outputs["credit"].as_deref(),
                Some("0")
            );
            // After the invariant breaks these are observations of the faulty
            // implementation outside the admitted domain, not further proofs.
            assert_eq!(paid(&broken), 2 * u128::from(amount));
        }
    }
}

#[test]
fn reach_unsafe_retirement_before_the_second_payment() {
    for (policy, input, n) in [(CLOSED_ONLY, BACKLOG, 5), (EMPTY_ONLY, OPEN, 3)] {
        let found = search(SPEC, policy, SYSTEM, ALPHABET, 5).unwrap();
        let mut first: Value = serde_json::from_slice(input).unwrap();
        first["events"].as_array_mut().unwrap().truncate(n);
        assert_eq!(found.history, Some(first));
        assert_eq!(paid(&found.trace.unwrap()), 40);
    }
    let safe = search(SPEC, SAFE, SYSTEM, ALPHABET, 5).unwrap();
    assert_eq!(safe.status, "exhausted");
    assert_eq!(safe.histories_checked, 1365);
}

#[test]
fn queue_at_capacity_neither_wraps_nor_loses_a_retry() {
    let spec = serde_json::from_slice(SPEC).unwrap();
    let model = serde_json::from_slice(SAFE).unwrap();
    for (count, event, expected) in [
        (u64::MAX - 1, 0, u64::MAX),
        (u64::MAX, 0, u64::MAX),
        (u64::MAX, 1, u64::MAX - 1),
    ] {
        let args = serde_json::from_value(json!({"amount":"1","pending":count.to_string(),
            "receipt":"true","closed":"false","issued":"true","action":event.to_string()}))
        .unwrap();
        let out = evaluate(&spec, &model, &args).unwrap();
        assert_eq!(out.outputs["next_pending"], Some(expected.to_string()));
        assert_eq!(out.outputs["credit"].as_deref(), Some("0"));
        assert!(out
            .checks
            .values()
            .all(|c| c.when == Some(false) || c.when == Some(true) && c.assertion == Some(true)));
    }
}

// Keep actual copies and a permanent list of credits. The reference pays
// from the journal so its answer does not depend on the receipt being tested.
#[derive(Default)]
struct Journal {
    pending: Vec<u64>,
    credits: Vec<u64>,
    closed: bool,
    retired: bool,
}

impl Journal {
    fn step(&mut self, action: u64, amount: u64) -> u64 {
        match action {
            0 if !self.closed && amount > 0 => self.pending.push(amount),
            1 => {
                if let Some(value) = self.pending.pop() {
                    if self.credits.is_empty() {
                        self.credits.push(value);
                        return value;
                    }
                }
            }
            2 if !self.credits.is_empty() => self.closed = true,
            3 if self.closed && self.pending.is_empty() => self.retired = true,
            _ => (),
        }
        0
    }
}

#[test]
fn replay_against_a_queue_and_permanent_credit_journal() {
    let prefixes: &[&[u64]] = &[
        &[],
        &[0],
        &[0, 0, 0],
        &[0, 1],
        &[0, 1, 0, 0],
        &[0, 0, 1, 2],
        &[0, 1, 2],
        &[0, 1, 2, 3],
    ];
    for amount in [0, 1, 40, u64::MAX] {
        for prefix in prefixes {
            for a in [0, 1, 2, 3, u64::MAX] {
                for b in [0, 1, 2, 3, u64::MAX] {
                    let actions = [*prefix, &[a, b]].concat();
                    let events: Vec<_> = actions
                        .iter()
                        .map(|a| json!({"action":a.to_string()}))
                        .collect();
                    let history =
                        json!({"constants":{"amount":amount.to_string()},"events":events})
                            .to_string();
                    let run = replay(SAFE, history.as_bytes());
                    assert_eq!(run.required_violations, 0);
                    let mut book = Journal::default();
                    for (step, action) in run.steps.iter().zip(actions) {
                        let expected = book.step(action, amount);
                        let issued = !book.credits.is_empty();
                        let out = &step.evaluation.outputs;
                        assert_eq!(out["credit"], Some(expected.to_string()));
                        assert_eq!(out["next_pending"], Some(book.pending.len().to_string()));
                        assert_eq!(out["next_issued"], Some(issued.to_string()));
                        assert_eq!(
                            out["next_receipt"],
                            Some((issued && !book.retired).to_string())
                        );
                        assert_eq!(out["next_closed"], Some(book.closed.to_string()));
                        assert_eq!(step.post_invariant, Some(true));
                    }
                }
            }
        }
    }
}

#[test]
fn the_permanent_journal_cannot_substitute_for_a_retired_receipt() {
    for bytes in [SAFE, CLOSED_ONLY, EMPTY_ONLY] {
        let model: Value = serde_json::from_slice(bytes).unwrap();
        for binding in model["bindings"].as_array().unwrap() {
            // Including intermediate bindings rules out an indirect read of
            // either the historical bit or its successor by operational logic.
            let text = binding["value"].to_string();
            assert!(!text.contains("\"next_issued\""));
            if binding["name"] != "next_issued" {
                assert!(!text.contains("\"issued\""), "{binding}");
            }
        }
    }
}
