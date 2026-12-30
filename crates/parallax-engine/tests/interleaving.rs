//! Check overlapping optimistic reads against a serial ledger in commit order.

use parallax_engine::{
    policy::Outcome,
    system::induct,
    trace::{search::search, trace, Trace},
};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/interleaving/spec.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/interleaving/system.json");
const SAFE: &[u8] = include_bytes!("../../../examples/interleaving/correct.json");
const STALE: &[u8] = include_bytes!("../../../examples/interleaving/stale.json");
const COMPETING: &[u8] = include_bytes!("../../../examples/interleaving/competing.json");
const CONFLICT: &[u8] = include_bytes!("../../../examples/interleaving/conflict.json");

#[tokio::test]
async fn only_the_rechecked_model_proves_every_obligation() {
    let spec: Value = serde_json::from_slice(SPEC).unwrap();
    let system: Value = serde_json::from_slice(SYSTEM).unwrap();
    assert_eq!(spec["definitions"][0]["value"], system["invariant"]);
    for (model, stale) in [(SAFE, false), (STALE, true)] {
        let result = induct(SPEC, model, SYSTEM, 5000).await.unwrap();
        assert_eq!(result.exit_code, u8::from(stale));
        let mut ids: Vec<_> = (1..=8).map(|i| format!("INT-{i:02}")).collect();
        ids.extend(["IND-BASE".into(), "IND-STEP".into()]);
        assert_eq!(result.report.results.len(), ids.len());
        for (entry, id) in result.report.results.iter().zip(ids) {
            assert_eq!(entry.requirement.id, id);
            assert!(entry.requirement.required && entry.requirement.approved);
            assert_eq!(entry.queries[0].status, "sat");
            let fails = stale && matches!(id.as_str(), "INT-06" | "INT-07" | "IND-STEP");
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

fn replay(model: &[u8], history: &[u8]) -> Trace {
    let run = trace(SPEC, model, SYSTEM, history).unwrap();
    assert!(!run.release_authority);
    assert_eq!(run.initial_invariant, Some(true));
    assert_eq!(run.steps.len(), run.events_requested);
    assert_eq!(run.stopped_reason, None);
    assert_eq!(run.unresolved_required, 0);
    run
}

fn out<'a>(run: &'a Trace, step: usize, name: &str) -> &'a str {
    run.steps[step].evaluation.outputs[name].as_deref().unwrap()
}

#[test]
fn each_stale_failure_is_reachable_from_reset_and_minimal_within_its_alphabet() {
    for (history, paid_twice, violations) in [
        (COMPETING, "110", &["INT-06", "INT-07"][..]),
        (CONFLICT, "90", &["INT-06"][..]),
    ] {
        let safe = replay(SAFE, history);
        assert_eq!(safe.required_violations, 0);
        assert_eq!(out(&safe, 3, "next_refunded"), "60");
        assert_eq!(out(&safe, 3, "next_amount_a"), "60");
        let failed = replay(STALE, history);
        assert!(failed.steps[..3]
            .iter()
            .all(|s| s.violated.is_empty() && s.post_invariant == Some(true)));
        assert_eq!(failed.steps[3].violated, violations);
        assert_eq!(failed.steps[3].post_invariant, Some(false));
        assert_eq!(out(&failed, 3, "next_refunded"), paid_twice);

        // Each four-event history also supplies four choices with replacement.
        let shortest = search(SPEC, STALE, SYSTEM, history, 4).unwrap();
        assert_eq!(shortest.status, "found");
        assert_eq!(shortest.histories_planned, 341);
        assert!(!shortest.release_authority);
        assert_eq!(
            shortest.history.unwrap(),
            serde_json::from_slice::<Value>(history).unwrap()
        );
        let safe = search(SPEC, SAFE, SYSTEM, history, 4).unwrap();
        assert_eq!(safe.status, "exhausted");
        assert_eq!(safe.histories_checked, 341);
    }
}

fn read(worker: usize, key: usize, amount: u64) -> Value {
    json!({"commit":"false","worker_1":(worker==1).to_string(),"key_b":(key==1).to_string(),"requested":amount.to_string()})
}

fn commit(worker: usize) -> Value {
    // Decoy fields must never replace the request observed by the read.
    json!({"commit":"true","worker_1":(worker==1).to_string(),"key_b":"true","requested":u64::MAX.to_string()})
}

fn check(paid: u64, events: Vec<Value>) -> Trace {
    let history = json!({"constants":{"paid":paid.to_string()},"events":events});
    let run = replay(SAFE, &serde_json::to_vec(&history).unwrap());
    assert!(
        run.steps
            .iter()
            .all(|s| s.violated.is_empty() && s.post_invariant == Some(true)),
        "{history}"
    );
    run
}

fn schedules(paid: u64, requests: [(usize, u64); 2]) {
    // Each worker has one request. Its first action reads and its second
    // commits. The six words cover every ordering preserving this constraint.
    for order in [
        [0, 0, 1, 1],
        [0, 1, 0, 1],
        [0, 1, 1, 0],
        [1, 1, 0, 0],
        [1, 0, 1, 0],
        [1, 0, 0, 1],
    ] {
        let mut seen = [false; 2];
        let mut ledger = [0u128; 2];
        let mut events = vec![];
        let mut expected = vec![];
        for worker in order {
            let (key, amount) = requests[worker];
            let mut credit = 0;
            if seen[worker] {
                events.push(commit(worker));
                // Eligibility can only shrink. A serial oracle needs no
                // snapshots because a rejected read cannot later become valid.
                if ledger[key] == 0
                    && ledger.iter().sum::<u128>() + u128::from(amount) <= u128::from(paid)
                {
                    ledger[key] = u128::from(amount);
                    credit = amount;
                }
            } else {
                events.push(read(worker, key, amount));
                seen[worker] = true;
            }
            expected.push((credit, ledger));
        }
        let run = check(paid, events);
        for (i, (credit, [a, b])) in expected.into_iter().enumerate() {
            assert_eq!(
                out(&run, i, "credit"),
                credit.to_string(),
                "{paid} {requests:?} {order:?}"
            );
            assert_eq!(out(&run, i, "next_amount_a"), a.to_string());
            assert_eq!(out(&run, i, "next_amount_b"), b.to_string());
            assert_eq!(out(&run, i, "next_refunded"), (a + b).to_string());
        }
    }
}

#[test]
fn all_serial_orders_and_overlaps_match_the_commit_order_ledger() {
    for first in 0..2 {
        for second in 0..2 {
            for a in 0..=3 {
                for b in 0..=3 {
                    schedules(2, [(first, a), (second, b)]);
                }
            }
            schedules(100, [(first, 60), (second, 30)]);
            schedules(0, [(first, 1), (second, 1)]);
            schedules(u64::MAX, [(first, u64::MAX - 1), (second, 1)]);
            schedules(u64::MAX, [(first, u64::MAX), (second, u64::MAX)]);
        }
    }
}

#[test]
fn busy_reads_and_empty_commits_cannot_redirect_an_attempt() {
    let run = check(
        100,
        vec![
            commit(0),
            read(0, 0, 60),
            read(0, 1, 20),
            read(1, 1, 50),
            commit(0),
            commit(1),
            read(1, 1, 40),
            commit(1),
            commit(1),
            read(0, 0, 1),
            commit(0),
        ],
    );
    assert_eq!(out(&run, 2, "next_pending_0"), "60");
    assert_eq!(out(&run, 2, "next_key_0"), "false");
    assert_eq!(out(&run, 4, "credit"), "60");
    assert_eq!(out(&run, 5, "credit"), "0");
    assert_eq!(out(&run, 5, "next_pending_1"), "0");
    assert_eq!(out(&run, 7, "credit"), "40");
    assert_eq!(out(&run, 10, "next_refunded"), "100");
}
