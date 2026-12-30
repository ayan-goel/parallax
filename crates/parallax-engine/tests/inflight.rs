//! Equal amounts must never substitute for matching refund identities.
use parallax_engine::{policy::Outcome, system::induct, trace::trace};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/inflight/spec.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/inflight/system.json");
const SAFE: &[u8] = include_bytes!("../../../examples/inflight/correct.json");
const HISTORY: &[u8] = include_bytes!("../../../examples/inflight/history.json");

fn mutate(name: &str, value: Value) -> Vec<u8> {
    let mut model: Value = serde_json::from_slice(SAFE).unwrap();
    let entry = model["bindings"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|b| b["name"] == name)
        .unwrap();
    assert_ne!(entry["value"], value);
    entry["value"] = value;
    serde_json::to_vec(&model).unwrap()
}

#[tokio::test]
async fn prove_every_rule_and_reproduce_each_fault_from_reset() {
    let spec: Value = serde_json::from_slice(SPEC).unwrap();
    let system: Value = serde_json::from_slice(SYSTEM).unwrap();
    assert_eq!(spec["definitions"][0]["value"], system["invariant"]);
    let mut ids: Vec<_> = (1..=13).map(|n| format!("FLT-{n:02}")).collect();
    ids.extend(["IND-BASE".into(), "IND-STEP".into()]);
    let mut overbook: Value = serde_json::from_slice(HISTORY).unwrap();
    overbook["events"][1]["amount"] = json!("51");
    let overbook = serde_json::to_vec(&overbook).unwrap();
    for (model, history, event, failures) in [
        (SAFE.to_vec(), HISTORY, 0, vec![]),
        (
            mutate("reply_matches", json!({"bool":true})),
            HISTORY,
            5,
            vec!["FLT-05", "FLT-10"],
        ),
        (
            mutate("consume_b", json!({"ref":"delivery"})),
            HISTORY,
            3,
            vec!["FLT-08", "FLT-09"],
        ),
        (
            mutate("pay_a", json!({"ref":"arrived_a"})),
            HISTORY,
            13,
            vec!["FLT-04"],
        ),
        (
            mutate("fits_b", json!({"le":[{"ref":"amount"},{"ref":"paid"}]})),
            overbook.as_slice(),
            2,
            vec!["FLT-07", "FLT-08", "FLT-12", "IND-STEP"],
        ),
    ] {
        let result = induct(SPEC, &model, SYSTEM, 5000).await.unwrap();
        assert_eq!(result.exit_code, u8::from(event > 0));
        assert_eq!(result.report.results.len(), ids.len());
        for (entry, id) in result.report.results.iter().zip(&ids) {
            assert_eq!(&entry.requirement.id, id);
            assert!(entry.requirement.approved && entry.requirement.required);
            assert_eq!(entry.queries[0].status, "sat");
            let fails = failures.contains(&id.as_str());
            assert_eq!(
                entry.outcome,
                if fails {
                    Outcome::Refuted
                } else {
                    Outcome::Proven
                },
                "{id} at {event}"
            );
            assert_eq!(entry.witness.is_some(), fails);
        }
        // A failing induction step need not be reachable. Recheck each fault
        // from an actual empty ledger and retain the first offending event.
        let run = trace(SPEC, &model, SYSTEM, history).unwrap();
        assert_eq!(run.steps.len(), 15);
        let first = run.steps.iter().position(|s| !s.violated.is_empty());
        assert_eq!(first.map(|i| i + 1).unwrap_or_default(), event);
        if event > 0 {
            let step = &run.steps[event - 1];
            assert_eq!(step.post_invariant, Some(event != 2));
            match event {
                5 => {
                    assert_eq!(step.violated, ["FLT-10"]);
                    assert_eq!(
                        step.evaluation.outputs["next_ack_b"].as_deref(),
                        Some("true")
                    );
                }
                13 => {
                    assert_eq!(step.violated, ["FLT-04"]);
                    assert_eq!(step.evaluation.outputs["credit_a"].as_deref(), Some("50"));
                }
                3 => {
                    // Consuming B on A's delivery also issues a credit for B.
                    assert_eq!(step.violated, ["FLT-08", "FLT-09"]);
                    for field in ["credit_a", "credit_b"] {
                        assert_eq!(step.evaluation.outputs[field].as_deref(), Some("50"));
                    }
                }
                _ => assert_eq!(step.violated, ["FLT-07", "FLT-08", "FLT-12"]),
            }
        }
        assert_eq!(
            trace(SPEC, SAFE, SYSTEM, history)
                .unwrap()
                .required_violations,
            0
        );
    }
}

#[derive(Default)]
struct Key {
    amount: Option<u64>,
    queued: bool,
    receipt: Option<u64>,
    ack: bool,
    done: bool,
}

type Event = (u64, usize, usize, u64);

// Track a separate spendable balance and ledger of actual provider credits.
// The model instead derives capacity from the two reservations at every step.
fn check(paid: u64, events: &[Event]) {
    let history: Vec<Value> = events
        .iter()
        .map(|(action, key, reply, amount)| {
            json!({
                "action":action.to_string(), "amount":amount.to_string(),
                "key_b": (*key==1).to_string(), "reply_b":(*reply==1).to_string()
            })
        })
        .collect();
    let history = json!({"constants":{"paid":paid.to_string()},"events":history});
    let run = trace(SPEC, SAFE, SYSTEM, &serde_json::to_vec(&history).unwrap()).unwrap();
    assert_eq!(run.initial_invariant, Some(true));
    assert_eq!(run.steps.len(), events.len());
    assert_eq!((run.required_violations, run.unresolved_required), (0, 0));
    let mut keys = [Key::default(), Key::default()];
    let mut available = paid;
    let mut total = 0u128;
    for (&(action, key, reply, amount), step) in events.iter().zip(run.steps) {
        let mut credits = [0, 0];
        let worker = &mut keys[key];
        match action {
            0 if !worker.done && amount > 0 => {
                if worker.amount.is_none() && amount <= available {
                    available -= amount;
                    worker.amount = Some(amount);
                }
                if worker.amount == Some(amount) {
                    worker.queued = true;
                }
            }
            1 if std::mem::take(&mut worker.queued) && worker.receipt.is_none() => {
                worker.receipt = worker.amount;
                credits[key] = worker.amount.unwrap();
            }
            2 if key == reply && !worker.done && worker.receipt == Some(amount) => {
                worker.ack = true
            }
            3 if worker.ack => {
                worker.done = true;
                worker.ack = false;
            }
            4 => {
                for k in &mut keys {
                    k.ack = false;
                }
            }
            _ => {}
        }
        assert_eq!(step.post_invariant, Some(true));
        let out = step.evaluation.outputs;
        for (i, k) in keys.iter().enumerate() {
            let suffix = ["a", "b"][i];
            for (name, expected) in [
                ("next_reserved", k.amount.unwrap_or(0).to_string()),
                ("next_queued", k.queued.to_string()),
                ("next_issued", k.receipt.is_some().to_string()),
                ("next_ack", k.ack.to_string()),
                ("next_done", k.done.to_string()),
                ("credit", credits[i].to_string()),
            ] {
                assert_eq!(out[&format!("{name}_{suffix}")].as_ref(), Some(&expected));
            }
            total += u128::from(credits[i]);
        }
        assert!(total <= u128::from(paid));
        assert_eq!(
            total,
            keys.iter()
                .map(|k| u128::from(k.receipt.unwrap_or(0)))
                .sum::<u128>()
        );
    }
}

#[test]
fn reorder_deliveries_and_crash_at_every_boundary() {
    for (paid, x, y) in [
        (0, 1, 0),
        (1, 0, 1),
        (100, 50, 50),
        (100, 60, 41),
        (100, 60, 40),
        (u64::MAX, u64::MAX, 1),
        (u64::MAX, 1, u64::MAX - 1),
        (u64::MAX, 0, u64::MAX),
    ] {
        for first in 0..2 {
            for delivered in 0..2 {
                let second = 1 - first;
                let schedule = [
                    (0, first, 0, x),
                    (0, second, 0, y),
                    (0, first, 1, x.saturating_add(1)),
                    (1, delivered, 0, 0),
                    (1, 1 - delivered, 0, 0),
                    (2, second, first, y),
                    (3, second, 0, 0),
                    (0, first, 0, x),
                    (2, first, first, x),
                    (2, first, second, x),
                    (3, first, 0, 0),
                    (1, first, 0, 0),
                    (2, second, second, y),
                    (3, second, 0, 0),
                    (u64::MAX, second, 0, u64::MAX),
                ];
                for at in 0..=schedule.len() {
                    let mut events = schedule.to_vec();
                    events.insert(at, (4, first, second, 0));
                    check(paid, &events);
                }
            }
        }
    }
}
