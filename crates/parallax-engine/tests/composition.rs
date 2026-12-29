use parallax_engine::{
    composition::{check, CompositionReport},
    policy::{Decision, Outcome},
};
use serde_json::{json, Value};

const CONTRACT: &[u8] = include_bytes!("../../../examples/contracts/contract.json");
const STRICT: &[u8] = include_bytes!("../../../examples/contracts/strict.json");
const CALLEE: &[u8] = include_bytes!("../../../examples/contracts/callee.json");
const REFACTOR: &[u8] = include_bytes!("../../../examples/contracts/refactor.json");
const BROKEN: &[u8] = include_bytes!("../../../examples/contracts/broken.json");
const CALLER: &[u8] = include_bytes!("../../../examples/contracts/caller.json");

async fn run(contract: &[u8], callee: &[u8], caller: &[u8]) -> CompositionReport {
    check(contract, callee, caller, 5000).await.unwrap()
}

fn edit(original: &[u8], path: &str, value: Value) -> Vec<u8> {
    let mut data: Value = serde_json::from_slice(original).unwrap();
    *data.pointer_mut(path).unwrap() = value;
    serde_json::to_vec(&data).unwrap()
}

#[tokio::test]
async fn implementation_only_edits_preserve_the_downstream_obligation() {
    let first = run(CONTRACT, CALLEE, CALLER).await;
    let second = run(CONTRACT, REFACTOR, CALLER).await;
    let revised = run(STRICT, CALLEE, CALLER).await;
    for report in [&first, &second, &revised] {
        assert_eq!(report.decision, Decision::Pass, "{report:?}");
        assert_eq!(report.exit_code, 0);
        assert!(report.blocked.is_empty());
        assert!(report
            .abstract_caller
            .as_ref()
            .unwrap()
            .scope
            .contains(&report.contract_sha256));
        assert!(report.caller_obligation_sha256.is_some());
        assert_eq!(
            report.abstract_caller.as_ref().unwrap().results[0]
                .queries
                .len(),
            2
        );
    }
    assert_ne!(first.callee_sha256, second.callee_sha256);
    assert_eq!(
        first.abstract_caller.as_ref().unwrap().spec_sha256,
        second.abstract_caller.as_ref().unwrap().spec_sha256
    );
    assert_eq!(
        first.abstract_caller.as_ref().unwrap().model_sha256,
        second.abstract_caller.as_ref().unwrap().model_sha256
    );
    assert_ne!(first.callee.smt_prefix, second.callee.smt_prefix);
    assert_eq!(
        first.caller_obligation_sha256,
        second.caller_obligation_sha256
    );
    assert_ne!(
        first.caller_obligation_sha256,
        revised.caller_obligation_sha256
    );
    let caller = first.abstract_caller.as_ref().unwrap();
    assert_eq!(
        caller.smt_prefix,
        second.abstract_caller.as_ref().unwrap().smt_prefix
    );
    assert_ne!(
        caller.smt_prefix,
        revised.abstract_caller.as_ref().unwrap().smt_prefix
    );
}

#[tokio::test]
async fn failed_prerequisites_have_witnesses_and_block_composition() {
    let bad = run(CONTRACT, BROKEN, CALLER).await;
    assert_eq!(bad.callee.results[0].outcome, Outcome::Refuted);
    assert!(bad.callee.results[0].witness.is_some());
    assert_eq!(bad.precondition.decision, Decision::Pass);

    let site = edit(CALLER, "/arguments/0/value", json!({"ref":"request"}));
    let invalid = run(CONTRACT, CALLEE, &site).await;
    assert_eq!(invalid.callee.decision, Decision::Pass);
    let witness = invalid.precondition.results[0].witness.as_ref().unwrap();
    assert_eq!(witness.inputs["request"], "0");

    for report in [bad, invalid] {
        assert_eq!(report.decision, Decision::Fail);
        assert!(report.abstract_caller.is_none());
        assert!(report.caller_obligation_sha256.is_none());
        assert_eq!(report.blocked.len(), 1);
        assert_eq!(report.blocked[0].id, "BUDGET");
        assert_eq!(report.blocked[0].revision, 1);
        assert_eq!(report.blocked[0].outcome, Outcome::NotRun);
    }
}

#[tokio::test]
async fn even_an_unused_undefined_actual_or_return_blocks_the_caller() {
    let undefined = json!({"div":[{"u64":1},0]});
    let pre = edit(CONTRACT, "/requires", json!({"bool":true}));
    let broken = edit(CALLER, "/arguments/0/value", undefined.clone());
    let report = run(&pre, CALLEE, &broken).await;
    assert_eq!(report.precondition.decision, Decision::Fail);
    assert!(report.abstract_caller.is_none());

    let post = edit(CONTRACT, "/ensures", json!({"bool":true}));
    let broken = edit(CALLEE, "/bindings/0/value", undefined);
    let report = run(&post, &broken, CALLER).await;
    assert_eq!(report.callee.decision, Decision::Fail);
    assert!(report.abstract_caller.is_none());
}

#[tokio::test]
async fn abstract_refutation_means_contract_insufficiency_not_concrete_reachability() {
    let stronger = edit(
        CALLER,
        "/requirements/0/assert",
        json!({"eq":[{"ref":"remaining"},{"u64":0}]}),
    );
    let weak = run(CONTRACT, CALLEE, &stronger).await;
    assert_eq!(weak.decision, Decision::Incomplete);
    assert_eq!(weak.exit_code, 2);
    assert!(weak.diagnostic.unwrap().contains("abstract"));
    let report = weak.abstract_caller.unwrap();
    assert_eq!(report.decision, Decision::Fail);
    let witness = report.results[0].witness.as_ref().unwrap();
    assert_ne!(witness.outputs["remaining"].as_deref(), Some("0"));
    assert_eq!(
        run(STRICT, CALLEE, &stronger).await.decision,
        Decision::Pass
    );
}

#[tokio::test]
async fn draft_vacuous_and_timeout_results_do_not_authorize_a_summary() {
    let draft = edit(CONTRACT, "/approved", json!(false));
    let vacuous = edit(CONTRACT, "/requires", json!({"bool":false}));
    let zero = check(CONTRACT, CALLEE, CALLER, 0).await.unwrap();
    let never = run(&vacuous, CALLEE, CALLER).await;
    assert_eq!(never.callee.results[0].outcome, Outcome::Unknown);
    for report in [zero, never, run(&draft, CALLEE, CALLER).await] {
        assert_ne!(report.decision, Decision::Pass);
        assert!(report.abstract_caller.is_none());
    }
}

#[tokio::test]
async fn reject_cycles_missing_results_and_privileged_references() {
    for name in ["allowance", "granted"] {
        let collision = edit(CALLER, "/inputs/0/name", json!(name));
        assert!(check(CONTRACT, CALLEE, &collision, 5000).await.is_err());
        let hidden = edit(
            CALLER,
            "/requirements/0/assert",
            json!({"defined":{"ref":name}}),
        );
        assert!(check(CONTRACT, CALLEE, &hidden, 5000).await.is_err());
        let cycle = edit(CALLER, "/arguments/0/value", json!({"ref":name}));
        let report = run(CONTRACT, CALLEE, &cycle).await;
        assert_eq!(report.precondition.results[0].outcome, Outcome::Unsupported);
        assert!(report.abstract_caller.is_none());
    }
    let absent = edit(CALLEE, "/bindings/0/name", json!("unused"));
    let report = run(CONTRACT, &absent, CALLER).await;
    assert_eq!(report.callee.results[0].outcome, Outcome::Unsupported);
    assert!(report.abstract_caller.is_none());
    let cycle = edit(CALLER, "/bindings/0/value", json!({"ref":"remaining"}));
    let report = run(CONTRACT, CALLEE, &cycle).await;
    assert_eq!(report.decision, Decision::Incomplete);
    assert_eq!(
        report.abstract_caller.unwrap().results[0].outcome,
        Outcome::Unsupported
    );
}

#[tokio::test]
async fn changed_contract_identity_invalidates_even_unchanged_solver_input() {
    let original = run(CONTRACT, CALLEE, CALLER).await;
    let revised = run(&edit(CONTRACT, "/revision", json!(2)), CALLEE, CALLER).await;
    assert_ne!(
        original.caller_obligation_sha256,
        revised.caller_obligation_sha256
    );
    let old = original.abstract_caller.unwrap();
    let new = revised.abstract_caller.unwrap();
    assert_ne!(old.scope, new.scope);
    assert_ne!(old.spec_sha256, new.spec_sha256);
    assert_eq!(old.smt_prefix, new.smt_prefix);
}

#[tokio::test]
async fn blocked_claims_retain_manifest_order_and_policy_flags() {
    let mut caller: Value = serde_json::from_slice(CALLER).unwrap();
    let mut extra = caller["requirements"][0].clone();
    extra["id"] = json!("EXTRA");
    extra["approved"] = json!(false);
    extra["required"] = json!(false);
    caller["requirements"].as_array_mut().unwrap().push(extra);
    let report = run(CONTRACT, BROKEN, &serde_json::to_vec(&caller).unwrap()).await;
    assert_eq!(report.blocked.len(), 2);
    assert_eq!(report.blocked[0].id, "BUDGET");
    assert!(report.blocked[0].approved && report.blocked[0].required);
    assert_eq!(report.blocked[1].id, "EXTRA");
    assert!(!report.blocked[1].approved && !report.blocked[1].required);
    assert!(report.blocked.iter().all(|f| f.outcome == Outcome::NotRun));
}

#[tokio::test]
async fn refinement_rechecks_frozen_requirements_and_distinguishes_reachable_failures() {
    let exact = include_bytes!("../../../examples/contracts/exact.json");
    let zero = edit(CALLEE, "/bindings/0/value", json!({"u64":0}));
    for (model, decision) in [(CALLEE, Decision::Pass), (zero.as_slice(), Decision::Fail)] {
        let report =
            parallax_engine::composition::check_with(CONTRACT, model, exact, 5000, None, true)
                .await
                .unwrap();
        assert_eq!(report.decision, decision);
        assert_eq!(report.abstract_caller.unwrap().decision, Decision::Fail);
        let concrete = report.concrete_caller.unwrap();
        assert_eq!(concrete.decision, decision);
        let source: Value = serde_json::from_slice(exact).unwrap();
        assert_eq!(
            serde_json::to_value(&concrete.results[0].requirement.assert).unwrap(),
            source["requirements"][0]["assert"]
        );
    }
    let blocked =
        parallax_engine::composition::check_with(CONTRACT, BROKEN, exact, 5000, None, true)
            .await
            .unwrap();
    assert!(blocked.concrete_caller.is_none());
    assert_eq!(blocked.decision, Decision::Fail);
}
