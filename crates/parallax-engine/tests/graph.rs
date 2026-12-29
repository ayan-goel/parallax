//! Four unconditional calls share a capped payment. Check wiring, prerequisite
//! evidence and the distinction between abstract and reachable failures.

use parallax_engine::{
    composition::graph::{check, GraphReport},
    policy::{Decision, Outcome},
};
use serde_json::{json, Value};

const PAYMENT: &[u8] = include_bytes!("../../../examples/graph/payment.json");

fn edit(source: &[u8], path: &str, value: Value) -> Vec<u8> {
    let mut graph: Value = serde_json::from_slice(source).unwrap();
    let entry = graph.pointer_mut(path).unwrap();
    assert_ne!(entry, &value);
    *entry = value;
    serde_json::to_vec(&graph).unwrap()
}

async fn run(source: &[u8], refine: bool) -> GraphReport {
    check(source, 5000, None, refine).await.unwrap()
}

fn blocked(report: &GraphReport, exit: u8) {
    assert_eq!(report.exit_code, exit);
    assert_eq!(report.calls.len(), 4);
    assert!(report.abstract_caller.is_none());
    assert!(report.concrete_caller.is_none());
    assert_eq!(report.blocked.len(), 2);
    for (claim, id) in report.blocked.iter().zip(["PAY-01", "PAY-02"]) {
        assert_eq!(claim.id, id);
        assert!(claim.required && claim.approved);
        assert_eq!(claim.revision, 1);
        assert_eq!(claim.outcome, Outcome::NotRun);
    }
}

#[tokio::test]
async fn out_of_order_diamond_checks_the_shared_dependency_once() {
    let report = run(PAYMENT, false).await;
    assert_eq!(report.exit_code, 0);
    assert!(report.blocked.is_empty());
    assert!(report.concrete_caller.is_none());
    assert_eq!(report.calls.len(), 4);
    assert_eq!(report.calls[0].name, "capped");
    assert_eq!(report.calls[3].name, "combined");
    for (name, dependencies) in [
        ("capped", vec![]),
        ("merchant", vec!["capped"]),
        ("reserve", vec!["capped"]),
        ("combined", vec!["capped", "merchant", "reserve"]),
    ] {
        let call = report.calls.iter().find(|c| c.name == name).unwrap();
        assert_eq!(call.dependencies, dependencies);
        for proof in [&call.callee, &call.precondition] {
            assert_eq!(proof.decision, Decision::Pass);
            assert_eq!(proof.results.len(), 1);
            let result = &proof.results[0];
            assert_eq!(result.outcome, Outcome::Proven);
            assert_eq!(result.queries[0].status, "sat");
            assert_eq!(result.queries[1].status, "unsat");
        }
    }
    let caller = report.abstract_caller.unwrap();
    assert_eq!(caller.results.len(), 2);
    for (claim, id) in caller.results.iter().zip(["PAY-01", "PAY-02"]) {
        assert_eq!(claim.requirement.id, id);
        assert_eq!(claim.outcome, Outcome::Proven);
        assert_eq!(claim.queries[0].status, "sat");
        assert_eq!(claim.queries[1].status, "unsat");
    }
}

#[tokio::test]
async fn two_sites_can_call_the_same_helper_but_must_agree_on_its_body() {
    let mut graph: Value = serde_json::from_slice(PAYMENT).unwrap();
    let mut extra = graph["calls"][3].clone();
    extra["name"] = json!("rechecked");
    extra["arguments"] = json!(["combined"]);
    graph["calls"].as_array_mut().unwrap().push(extra);
    graph["bindings"][0]["value"] = json!({"ref":"rechecked"});
    let source = serde_json::to_vec(&graph).unwrap();
    let report = run(&source, false).await;
    assert_eq!(report.exit_code, 0);
    assert_eq!(report.calls.len(), 5);
    assert_eq!(report.calls[4].name, "rechecked");
    assert_eq!(
        report.calls[4].dependencies,
        ["capped", "combined", "merchant", "reserve"]
    );
    assert_eq!(report.calls[4].callee.results[0].requirement.id, "CAP");

    let mismatch = edit(
        &source,
        "/calls/4/implementation/bindings/0/value",
        json!({"u64":0}),
    );
    assert!(check(&mismatch, 5000, None, false).await.is_err());
}

#[tokio::test]
async fn malformed_graphs_cannot_capture_hidden_results_or_form_cycles() {
    let mut hidden_guard: Value = serde_json::from_slice(PAYMENT).unwrap();
    hidden_guard["requirements"][0]["when"] = json!({"defined":{"ref":"reserve"}});
    let bad = serde_json::to_vec(&hidden_guard).unwrap();
    assert!(check(&bad, 5000, None, false).await.is_err());

    for (path, value) in [
        ("/calls/3/arguments", json!(["combined"])),
        ("/calls/0/arguments", json!(["combined", "reserve"])),
        ("/calls/0/arguments", json!(["merchant"])),
        ("/calls/1/arguments", json!(["missing"])),
        ("/inputs/0/type", json!("bool")),
        ("/calls/1/name", json!("merchant")),
        ("/calls/1/name", json!("gross")),
        ("/calls/1/contract/id", json!("CAP")),
        (
            "/calls/1/implementation/bindings/0/value",
            json!({"ref":"gross"}),
        ),
        ("/bindings/0/name", json!("merchant")),
        (
            "/requirements/0/assert",
            json!({"defined":{"ref":"merchant"}}),
        ),
    ] {
        let bad = edit(PAYMENT, path, value.clone());
        assert!(
            check(&bad, 5000, None, false).await.is_err(),
            "{path} = {value}"
        );
    }
}

#[tokio::test]
async fn faulty_cap_breaks_both_call_sites_and_cannot_be_refined_away() {
    let bad = edit(
        PAYMENT,
        "/calls/3/implementation/bindings/0/value",
        json!({"u64":10001}),
    );
    let report = run(&bad, true).await;
    blocked(&report, 1);
    for call in report.calls {
        let faulty = call.name == "capped";
        let bad_site = matches!(call.name.as_str(), "merchant" | "reserve");
        for (proof, fails) in [(call.callee, faulty), (call.precondition, bad_site)] {
            let expected = if fails {
                Outcome::Refuted
            } else {
                Outcome::Proven
            };
            assert_eq!(proof.results[0].outcome, expected, "{}", call.name);
            assert_eq!(proof.results[0].witness.is_some(), fails);
        }
    }
}

#[tokio::test]
async fn uncapped_argument_blocks_the_caller_even_with_valid_implementations() {
    let bad = edit(PAYMENT, "/calls/2/arguments", json!(["gross"]));
    let report = run(&bad, true).await;
    blocked(&report, 1);
    for call in report.calls {
        assert_eq!(call.callee.decision, Decision::Pass);
        let result = &call.precondition.results[0];
        if matches!(call.name.as_str(), "merchant" | "combined") {
            assert_eq!(result.outcome, Outcome::Refuted);
            let witness = result.witness.as_ref().unwrap();
            assert!(witness.inputs["gross"].parse::<u64>().unwrap() > 10000);
        } else {
            assert_eq!(result.outcome, Outcome::Proven);
        }
    }
}

#[tokio::test]
async fn unapproved_or_timed_out_contracts_never_authorize_composition() {
    let draft = edit(PAYMENT, "/calls/3/contract/approved", json!(false));
    blocked(&run(&draft, true).await, 2);
    blocked(&check(PAYMENT, 0, None, true).await.unwrap(), 2);
}

#[tokio::test]
async fn weak_sum_guarantee_requires_exact_replay_before_a_caller_decision() {
    // Simulate a trusted contract promising a range only. Both implementations
    // meet that promise, but only one accounts for every cent.
    let weak = edit(
        PAYMENT,
        "/calls/0/contract/ensures",
        json!({"le":[{"ref":"total"},{"u64":20000}]}),
    );
    let abstract_only = run(&weak, false).await;
    assert_eq!(abstract_only.exit_code, 2);
    assert_eq!(
        abstract_only.abstract_caller.unwrap().decision,
        Decision::Fail
    );
    assert!(abstract_only.concrete_caller.is_none());

    let zero = edit(
        &weak,
        "/calls/0/implementation/bindings/0/value",
        json!({"u64":0}),
    );
    let original: Value = serde_json::from_slice(PAYMENT).unwrap();
    for (model, exit) in [(&weak, 0), (&zero, 1)] {
        let report = run(model, true).await;
        assert_eq!(report.exit_code, exit);
        assert_eq!(report.abstract_caller.unwrap().decision, Decision::Fail);
        let concrete = report.concrete_caller.unwrap();
        assert_eq!(concrete.results.len(), 2);
        for (i, result) in concrete.results.iter().enumerate() {
            assert_eq!(
                json!(result.requirement.assert),
                original["requirements"][i]["assert"]
            );
        }
        if exit == 1 {
            let witness = concrete.results[0].witness.as_ref().unwrap();
            assert_ne!(witness.inputs["gross"], "0");
            assert_eq!(witness.outputs["disbursed"].as_deref(), Some("0"));
            assert_eq!(concrete.results[1].outcome, Outcome::Proven);
        }
    }
}
