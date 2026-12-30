//! Audit the ordered proof chain of a diamond with a shared ancestor.
use parallax_engine::{
    composition::graph::{
        check,
        evidence::{audit, Audit},
    },
    verify::CacheOptions,
};
use serde_json::{json, Value};

const PAYMENT: &[u8] = include_bytes!("../../../examples/graph/payment.json");
const BUDGET: u64 = 5000;

async fn save(graph: &[u8], refine: bool) -> Value {
    json!(check(graph, BUDGET, None, refine).await.unwrap())
}

async fn replay(saved: &Value, graph: &[u8], refine: bool) -> Audit {
    audit(
        &serde_json::to_vec_pretty(saved).unwrap(),
        graph,
        BUDGET,
        refine,
    )
    .await
}

#[tokio::test]
async fn each_site_and_its_transitive_dependencies_are_reconstructed_in_order() {
    let saved = save(PAYMENT, false).await;
    let result = replay(&saved, PAYMENT, false).await;
    assert_eq!(result.exit_code, 0, "{result:?}");
    assert_eq!(result.saved_decision.as_deref(), Some("pass"));
    assert!(!result.release_authority);
    assert_eq!(result.stages.len(), 9);
    for (i, name) in ["capped", "merchant", "reserve", "combined"]
        .iter()
        .enumerate()
    {
        for (j, kind) in ["callee", "precondition"].iter().enumerate() {
            let stage = &result.stages[2 * i + j];
            assert_eq!(stage.name, format!("{name}.{kind}"));
            assert_eq!(stage.audit.queries_replayed, 2);
        }
    }
    assert_eq!(result.stages[8].name, "abstract_caller");
    assert_eq!(result.stages[8].audit.queries_replayed, 4);

    // Retain both immediate parents but hide their shared ancestor.
    let mut changed = saved.clone();
    changed["calls"][3]["dependencies"] = json!(["merchant", "reserve"]);
    assert_eq!(replay(&changed, PAYMENT, false).await.exit_code, 2);
    let mut reordered = saved;
    reordered["calls"].as_array_mut().unwrap().swap(1, 2);
    assert_eq!(replay(&reordered, PAYMENT, false).await.exit_code, 2);
}

#[tokio::test]
async fn unchanged_verdict_cannot_hide_an_edited_graph_or_incomplete_evidence() {
    let saved = save(PAYMENT, false).await;
    let changed = [PAYMENT, b" "].concat();
    let wrong_graph = replay(&saved, &changed, false).await;
    assert_eq!(wrong_graph.exit_code, 2);
    assert!(wrong_graph.stages.is_empty());

    for (path, replacement) in [
        ("/calls/0/implementation_sha256", json!("0".repeat(64))),
        ("/calls/0/callee/results", json!([])),
        (
            "/calls/0/precondition/results/0/queries/0/suffix",
            json!("(exit)"),
        ),
        ("/calls/3/arguments", json!(["reserve", "merchant"])),
        ("/contracts_sha256", json!("0".repeat(64))),
        (
            "/abstract_caller/results",
            json!([saved["abstract_caller"]["results"][0]]),
        ),
    ] {
        let mut edited = saved.clone();
        *edited.pointer_mut(path).unwrap() = replacement;
        assert_eq!(replay(&edited, PAYMENT, false).await.exit_code, 2, "{path}");
    }

    let bytes = serde_json::to_vec(&saved).unwrap();
    assert_eq!(audit(&bytes, PAYMENT, BUDGET - 1, false).await.exit_code, 2);
    let duplicate = String::from_utf8(bytes).unwrap().replacen(
        r#""status":"sat""#,
        r#""statu\u0073":"sat","status":"sat""#,
        1,
    );
    let malformed = audit(duplicate.as_bytes(), PAYMENT, BUDGET, false).await;
    assert_eq!(malformed.exit_code, 2);
    assert!(malformed.stages.is_empty());
}

#[tokio::test]
async fn failed_cap_blocks_every_caller_claim_but_all_sites_still_replay() {
    let mut graph: Value = serde_json::from_slice(PAYMENT).unwrap();
    graph["calls"][3]["implementation"]["bindings"][0]["value"] = json!({"u64":10001});
    let graph = serde_json::to_vec(&graph).unwrap();
    let mut saved = save(&graph, true).await;
    let result = replay(&saved, &graph, true).await;
    assert_eq!(result.exit_code, 0, "{result:?}");
    assert_eq!(result.saved_decision.as_deref(), Some("fail"));
    assert!(!result.release_authority);
    assert_eq!(result.stages.len(), 8);
    for i in [0, 3, 5] {
        assert_eq!(
            result.stages[i].audit.saved_decision.as_deref(),
            Some("fail")
        );
    }
    saved["blocked"].as_array_mut().unwrap().pop().unwrap();
    assert_eq!(replay(&saved, &graph, true).await.exit_code, 2);
}

#[tokio::test]
async fn abstract_refutation_and_exact_refinement_remain_separate() {
    let mut weak: Value = serde_json::from_slice(PAYMENT).unwrap();
    weak["calls"][0]["contract"]["ensures"] = json!({"le":[{"ref":"total"},{"u64":20000}]});
    let graph = serde_json::to_vec(&weak).unwrap();
    for (refine, decision) in [(false, "incomplete"), (true, "pass")] {
        let saved = save(&graph, refine).await;
        let result = replay(&saved, &graph, refine).await;
        assert_eq!(result.exit_code, 0, "{result:?}");
        assert_eq!(result.saved_decision.as_deref(), Some(decision));
        assert_eq!(result.stages.len(), if refine { 10 } else { 9 });
        assert_eq!(
            result.stages[8].audit.saved_decision.as_deref(),
            Some("fail")
        );
        if refine {
            assert_eq!(result.stages[9].name, "concrete_caller");
            assert_eq!(
                result.stages[9].audit.saved_decision.as_deref(),
                Some("pass")
            );
        }
        assert_eq!(replay(&saved, &graph, !refine).await.exit_code, 2);
    }
}

#[tokio::test]
async fn reused_v2_caller_requires_fresh_queries_even_after_store_removal() {
    let mut saved = {
        let dir = tempfile::tempdir().unwrap();
        let opts = CacheOptions {
            dir: &dir.path().join("store"),
            fresh: false,
        };
        check(PAYMENT, BUDGET, Some(opts), false).await.unwrap();
        json!(check(PAYMENT, BUDGET, Some(opts), false).await.unwrap())
    };
    assert_eq!(saved["abstract_caller"]["cache"]["reused"], 2);
    let result = replay(&saved, PAYMENT, false).await;
    assert_eq!(result.exit_code, 0, "{result:?}");
    assert_eq!(result.stages[8].audit.queries_replayed, 4);
    saved["abstract_caller"]["results"][1]["cache"]["key"] = json!("0".repeat(64));
    assert_eq!(replay(&saved, PAYMENT, false).await.exit_code, 2);
}
