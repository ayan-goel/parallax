use parallax_engine::{
    composition::{
        check_with,
        evidence::{audit, Audit},
    },
    verify::CacheOptions,
};
use serde_json::{json, Value};

const CONTRACT: &[u8] = include_bytes!("../../../examples/contracts/contract.json");
const CALLEE: &[u8] = include_bytes!("../../../examples/contracts/callee.json");
const BROKEN: &[u8] = include_bytes!("../../../examples/contracts/broken.json");
const CALLER: &[u8] = include_bytes!("../../../examples/contracts/caller.json");
const EXACT: &[u8] = include_bytes!("../../../examples/contracts/exact.json");

async fn save(callee: &[u8], caller: &[u8], refine: bool) -> Value {
    json!(check_with(CONTRACT, callee, caller, 5000, None, refine)
        .await
        .unwrap())
}

async fn replay(saved: &Value, callee: &[u8], caller: &[u8], refine: bool) -> Audit {
    audit(
        &serde_json::to_vec_pretty(saved).unwrap(),
        CONTRACT,
        callee,
        caller,
        5000,
        refine,
    )
    .await
}

#[tokio::test]
async fn abstract_failure_and_both_refinement_outcomes_are_distinct() {
    let zero = br#"{"version":1,"bindings":[{"name":"granted","value":{"u64":0}}]}"#;
    for (callee, refine, decision) in [
        (CALLEE, false, "incomplete"),
        (CALLEE, true, "pass"),
        (zero.as_slice(), true, "fail"),
    ] {
        let saved = save(callee, EXACT, refine).await;
        let result = replay(&saved, callee, EXACT, refine).await;
        assert_eq!(result.exit_code, 0, "{result:?}");
        assert_eq!(result.saved_decision.as_deref(), Some(decision));
        assert_eq!(result.refine, refine);
        assert!(!result.release_authority);
        assert_eq!(result.stages.len(), if refine { 4 } else { 3 });
        assert_eq!(
            result.stages[2].audit.saved_decision.as_deref(),
            Some("fail")
        );
        for stage in result.stages {
            assert_eq!(stage.audit.queries_replayed, 2);
            assert_eq!(stage.audit.solver_agreement, "passed");
            assert_eq!(stage.audit.certificate, "unavailable");
        }
        assert_eq!(replay(&saved, callee, EXACT, !refine).await.exit_code, 2);
    }
}

#[tokio::test]
async fn blocked_claims_are_reconstructed_and_cannot_be_swapped_for_a_proof() {
    let mut invalid_site: Value = serde_json::from_slice(CALLER).unwrap();
    invalid_site["arguments"][0]["value"] = json!({"ref":"request"});
    let invalid_site = serde_json::to_vec(&invalid_site).unwrap();
    let unrelated = save(CALLEE, CALLER, false).await;
    for (callee, caller) in [(BROKEN, CALLER), (CALLEE, invalid_site.as_slice())] {
        let saved = save(callee, caller, true).await;
        let result = replay(&saved, callee, caller, true).await;
        assert_eq!(result.exit_code, 0, "{result:?}");
        assert_eq!(result.saved_decision.as_deref(), Some("fail"));
        assert_eq!(result.stages.len(), 2);
        for (key, value) in [
            ("blocked", json!([])),
            ("abstract_caller", unrelated["abstract_caller"].clone()),
            ("decision", json!("pass")),
        ] {
            let mut changed = saved.clone();
            changed[key] = value;
            let result = replay(&changed, callee, caller, true).await;
            assert_eq!(result.exit_code, 2, "{key}");
            assert_eq!(result.stages.len(), 2);
        }
    }
}

#[tokio::test]
async fn changed_inputs_and_duplicate_nested_fields_fail_before_replay() {
    let saved = save(CALLEE, CALLER, false).await;
    let bytes = serde_json::to_vec(&saved).unwrap();
    let changed = [CONTRACT, b" "].concat();
    for (contract, callee, caller) in [
        (changed.as_slice(), CALLEE, CALLER),
        (CONTRACT, BROKEN, CALLER),
        (CONTRACT, CALLEE, EXACT),
    ] {
        let result = audit(&bytes, contract, callee, caller, 5000, false).await;
        assert_eq!(result.exit_code, 2);
        assert!(result.stages.is_empty());
    }
    let edited = String::from_utf8(bytes).unwrap().replacen(
        r#""status":"sat""#,
        r#""statu\u0073":"sat","status":"sat""#,
        1,
    );
    let result = audit(edited.as_bytes(), CONTRACT, CALLEE, CALLER, 5000, false).await;
    assert_eq!(result.exit_code, 2);
    assert!(result.stages.is_empty());
    let wrong_budget = audit(
        &serde_json::to_vec(&saved).unwrap(),
        CONTRACT,
        CALLEE,
        CALLER,
        4999,
        false,
    )
    .await;
    assert_eq!(wrong_budget.exit_code, 2);
    assert_eq!(wrong_budget.stages[0].audit.queries_replayed, 0);
}

#[tokio::test]
async fn tampered_proof_chain_never_passes() {
    let saved = save(CALLEE, EXACT, true).await;
    for (path, forged) in [
        ("/callee/results/0/queries/1/suffix", json!("(exit)")),
        ("/precondition/results", json!([])),
        (
            "/abstract_caller/results/0/witness/outputs/remaining",
            json!("0"),
        ),
        ("/concrete_caller/results/0/assert", json!({"bool":true})),
        ("/concrete_caller", Value::Null),
        ("/caller_obligation_sha256", json!("0".repeat(64))),
        ("/diagnostic", Value::Null),
        ("/exit_code", json!(1)),
    ] {
        let mut changed = saved.clone();
        *changed.pointer_mut(path).unwrap() = forged;
        let result = replay(&changed, CALLEE, EXACT, true).await;
        assert_eq!(result.exit_code, 2, "{path}");
        if path.starts_with("/callee") {
            assert_eq!(result.stages.len(), 1);
            assert_eq!(result.stages[0].audit.queries_replayed, 0);
        }
    }
    for path in ["/decision", "/callee/decision"] {
        let mut forged = saved.clone();
        *forged.pointer_mut(path).unwrap() = json!("pass\nforged");
        let result = replay(&forged, CALLEE, EXACT, true).await;
        assert_eq!(result.exit_code, 2);
        assert!(!serde_json::to_string(&result).unwrap().contains("forged"));
    }
    let mut missing = saved;
    missing.as_object_mut().unwrap().remove("blocked");
    assert_eq!(replay(&missing, CALLEE, EXACT, true).await.exit_code, 2);
}

#[tokio::test]
async fn reused_abstract_proof_is_rechecked_without_a_store() {
    let mut saved = {
        let cache = tempfile::tempdir().unwrap();
        let opts = CacheOptions {
            dir: &cache.path().join("store"),
            fresh: false,
        };
        check_with(CONTRACT, CALLEE, CALLER, 5000, Some(opts), false)
            .await
            .unwrap();
        json!(
            check_with(CONTRACT, CALLEE, CALLER, 5000, Some(opts), false)
                .await
                .unwrap()
        )
    };
    assert_eq!(saved["abstract_caller"]["cache"]["reused"], 1);
    let result = replay(&saved, CALLEE, CALLER, false).await;
    assert_eq!(result.exit_code, 0, "{result:?}");
    assert_eq!(result.stages[2].audit.queries_replayed, 2);
    saved["abstract_caller"]["results"][0]["cache"]["key"] = json!("0".repeat(64));
    let invalid = replay(&saved, CALLEE, CALLER, false).await;
    assert_eq!(invalid.exit_code, 2);
    assert_eq!(invalid.stages[2].audit.queries_replayed, 0);
}
