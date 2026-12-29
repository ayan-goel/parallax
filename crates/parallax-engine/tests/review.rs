use parallax_engine::review::{compare, Change, ClaimReview, ReviewCheck, ReviewReport};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");

fn fees() -> Value {
    serde_json::from_slice(SPEC).unwrap()
}

fn bytes(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).unwrap()
}

async fn review(proposal: Value) -> ReviewReport {
    let report = compare(SPEC, &bytes(&proposal), 5000).await.unwrap();
    assert_eq!(report.exit_code, 2, "{:#?}", report.claims);
    report
}

fn check<'a>(r: &'a ClaimReview, purpose: &str) -> &'a ReviewCheck {
    r.checks.iter().find(|q| q.purpose == purpose).unwrap()
}

#[tokio::test]
async fn approval_is_per_content_and_revision_and_cannot_be_self_granted() {
    let mut proposal = fees();
    proposal["requirements"].as_array_mut().unwrap().reverse();
    let report = compare(SPEC, &bytes(&proposal), 0).await.unwrap();
    assert_eq!(report.exit_code, 0);
    assert!(report.solver_version.is_none());
    assert_ne!(report.before_sha256, report.after_sha256);
    assert!(report.claims.iter().all(|c| c.approval_retained));
    assert_eq!(report.claims[0].id, "FEE-05");

    let mut draft = fees();
    draft["requirements"][0]["approved"] = false.into();
    let unchanged = compare(&bytes(&draft), &bytes(&draft), 0).await.unwrap();
    assert_eq!(unchanged.exit_code, 2);
    assert!(!unchanged.claims[0].approval_retained);
    let grant = compare(&bytes(&draft), SPEC, 0).await.unwrap();
    assert_eq!(grant.exit_code, 2);
    assert_eq!(grant.claims[0].changes, vec![Change::Approval]);
    assert!(!grant.claims[0].approval_retained);

    proposal["requirements"][0]["revision"] = 2.into();
    proposal["requirements"][1]["description"] = "changed intent".into();
    let report = review(proposal).await;
    assert_eq!(report.claims[0].changes, vec![Change::Revision]);
    assert_eq!(report.claims[1].changes, vec![Change::Description]);
    assert!(report.claims[2..].iter().all(|c| c.approval_retained));
}

#[tokio::test]
async fn deleted_added_advisory_and_empty_manifests_remain_visible() {
    let mut proposal = fees();
    proposal["requirements"][0]["id"] = "NEW".into();
    proposal["requirements"][1]["required"] = false.into();
    let report = review(proposal.clone()).await;
    assert_eq!(report.claims[0].changes, vec![Change::Added]);
    assert_eq!(report.claims[1].changes, vec![Change::Downgraded]);
    assert_eq!(report.claims[5].changes, vec![Change::Deleted]);
    assert_eq!(report.claims[5].id, "FEE-01");
    assert!(report.claims[5].before.is_some() && report.claims[5].after.is_none());

    proposal["requirements"] = json!([]);
    let report = review(proposal.clone()).await;
    assert_eq!(report.claims.len(), 5);
    let empty = bytes(&proposal);
    assert_eq!(compare(&empty, &empty, 0).await.unwrap().exit_code, 2);
}

#[tokio::test]
async fn transitive_guard_change_loses_only_the_threshold_case() {
    let mut old = fees();
    let mut eligibility = old["definitions"][0].clone();
    eligibility["name"] = "fee_rule".into();
    old["definitions"][0]["value"] = json!({"ref":"fee_rule"});
    old["definitions"]
        .as_array_mut()
        .unwrap()
        .insert(0, eligibility);
    let mut new = old.clone();
    let threshold = &mut new["definitions"][0]["value"]["and"][1]["not"];
    *threshold = json!({"lt":[{"ref":"monthly_volume"},{"u64":100000000}]});
    let report = compare(&bytes(&old), &bytes(&new), 5000).await.unwrap();
    assert_eq!(report.exit_code, 2);
    for c in &report.claims[..2] {
        assert_eq!(c.before, c.after);
        assert_eq!(c.changes, vec![Change::Guard]);
        assert!(!c.approval_retained);
    }
    assert!(report.claims[2..].iter().all(|c| c.approval_retained));
    let lost = check(&report.claims[0], "lost_coverage");
    assert_eq!(lost.status, "witness");
    let point = lost.witness.as_ref().unwrap();
    assert_eq!(point.inputs["monthly_volume"], "100000000");
    assert_eq!(point.inputs["enterprise"], "true");
    assert_eq!(point.inputs.len(), 3);
    assert_eq!(point.before.when, Some(true));
    assert_eq!(point.after.when, Some(false));
    assert_eq!(check(&report.claims[1], "lost_coverage").status, "unsat");
    assert_eq!(
        lost.assignment.as_ref().unwrap().len(),
        report.assignment_order.len()
    );
    assert!(report
        .solver_version
        .as_ref()
        .unwrap()
        .starts_with("Z3 version"));
}

#[tokio::test]
async fn weaker_assertion_witness_shares_arbitrary_outputs_including_undefined() {
    let mut proposal = fees();
    proposal["requirements"][0]["assert"] = json!({"and":[
        {"defined":{"ref":"old_fee"}},{"defined":{"ref":"new_fee"}}
    ]});
    proposal["requirements"][4]["assert"] = json!({"defined":{"ref":"new_fee"}});
    let report = review(proposal).await;
    assert_eq!(report.claims[0].changes, vec![Change::Assertion]);
    let weaker = check(&report.claims[0], "weaker_assertion")
        .witness
        .as_ref()
        .unwrap();
    assert_eq!(weaker.before.assertion, Some(false));
    assert_eq!(weaker.after.assertion, Some(true));
    assert_ne!(weaker.outputs["old_fee"], weaker.outputs["new_fee"]);
    let absent = check(&report.claims[4], "weaker_assertion")
        .witness
        .as_ref()
        .unwrap();
    assert!(absent.outputs["old_fee"].is_none());
    assert!(absent.outputs["new_fee"].is_some());
}

#[tokio::test]
async fn equivalent_edits_still_require_review_and_zero_budget_is_unresolved() {
    let mut proposal = fees();
    let original = proposal["requirements"][0]["assert"].clone();
    proposal["requirements"][0]["assert"] = json!({"and":[original,{"bool":true}]});
    let report = review(proposal.clone()).await;
    assert_eq!(report.claims[0].checks.len(), 3);
    assert!(report.claims[0].checks.iter().all(|q| q.status == "unsat"));
    assert!(!report.claims[0].approval_retained);
    let report = compare(SPEC, &bytes(&proposal), 0).await.unwrap();
    assert_eq!(report.exit_code, 2);
    assert_eq!(report.claims[0].checks.len(), 3);
    assert!(report.claims[0]
        .checks
        .iter()
        .all(|q| q.status == "unresolved" && q.reason.is_some()));
}

#[tokio::test]
async fn undefined_guard_is_unresolved_even_if_other_queries_are_unsat() {
    let mut proposal = fees();
    proposal["requirements"][4]["when"] = json!({"eq":[
        {"div":[{"ref":"amount"},0]}, {"u64":0}
    ]});
    let report = review(proposal).await;
    let q = check(&report.claims[4], "undefined_guard");
    assert_eq!(q.status, "unresolved");
    assert_eq!(q.witness.as_ref().unwrap().after.when, None);
    assert_eq!(check(&report.claims[4], "lost_coverage").status, "unsat");
}

#[tokio::test]
async fn incompatible_scope_or_domain_has_no_false_witness() {
    let mut proposal = fees();
    proposal["scope"] = "Added assumption".into();
    proposal["inputs"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"region","type":"bool"}));
    proposal["outputs"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"extra","type":"u128"}));
    let report = review(proposal).await;
    assert!(report.diagnostic.unwrap().contains("unresolved"));
    for c in report.claims {
        assert_eq!(
            c.changes,
            vec![Change::Scope, Change::Inputs, Change::Outputs]
        );
        assert!(c.checks.is_empty());
        assert!(!c.approval_retained);
    }
}

#[tokio::test]
async fn unknown_names_and_duplicate_ids_are_rejected_before_comparison() {
    let mut proposal = fees();
    proposal["requirements"][0]["when"] = json!({"ref":"_review_0"});
    assert!(compare(SPEC, &bytes(&proposal), 0)
        .await
        .unwrap_err()
        .contains("unknown"));
    proposal["requirements"][0]["when"] = json!({"defined":{"ref":"new_fee"}});
    assert!(compare(SPEC, &bytes(&proposal), 0)
        .await
        .unwrap_err()
        .contains("unknown"));
    proposal["requirements"][0]["when"] = json!({"bool":true});
    proposal["requirements"][1]["id"] = "FEE-01".into();
    assert!(compare(&bytes(&proposal), SPEC, 0)
        .await
        .unwrap_err()
        .contains("duplicate"));
}

#[tokio::test]
async fn wide_and_bool_observations_and_colliding_names_have_exact_replay() {
    let old = json!({
        "version":1,"scope":"mixed output test",
        "inputs":[{"name":"_review_0","type":"bool"}],
        "outputs":[{"name":"wide","type":"u128"},{"name":"flag","type":"bool"}],
        "definitions":[{"name":"_review_1","value":{"ref":"_review_0"}}],
        "requirements":[{"id":"CHECK","revision":1,"description":"require defined outputs",
            "approved":true,"required":true,"when":{"ref":"_review_1"},
            "assert":{"and":[{"defined":{"ref":"wide"}},{"defined":{"ref":"flag"}}]}}]
    });
    let mut new = old.clone();
    new["requirements"][0]["assert"] =
        json!({"not":{"or":[{"defined":{"ref":"wide"}},{"defined":{"ref":"flag"}}]}});
    let report = compare(&bytes(&old), &bytes(&new), 5000).await.unwrap();
    assert_eq!(report.exit_code, 2);
    let witness = check(&report.claims[0], "weaker_assertion")
        .witness
        .as_ref()
        .unwrap();
    assert_eq!(witness.inputs["_review_0"], "true");
    assert_eq!(witness.outputs["flag"], None);
    assert_eq!(witness.outputs["wide"], None);
}
