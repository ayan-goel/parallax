//! Correlate paths reported by source inspection with observed return values.
//! The fee fixture supplies the signature only. The numbered leaves are probes.
use std::collections::{BTreeMap, BTreeSet};

use parallax_engine::policy::Outcome;
use parallax_rust::{
    compare,
    inspect::{inspect_with_spans, Expression, SpannedInspection},
    replay,
};

const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");
const PROBE: &str = "pub fn fee_cents(amount:u64, monthly_volume:u64, enterprise:bool)->u64 {
    if enterprise && monthly_volume >= 100 {
        if amount >= 40 { 11 } else { 12 }
    } else if amount >= 40 { 13 }
      else if monthly_volume >= 18446744073709551615 { 14 }
      else { 15 }
}";

fn text<'a>(source: &'a str, expr: &Expression) -> &'a str {
    &source[expr.span.start.byte..expr.span.end.byte]
}

fn inputs(amount: u64, volume: u64, enterprise: bool) -> BTreeMap<String, String> {
    BTreeMap::from([
        ("amount".into(), amount.to_string()),
        ("monthly_volume".into(), volume.to_string()),
        ("enterprise".into(), enterprise.to_string()),
    ])
}

// Evaluate only the known predicates of this probe. The route to a leaf
// comes entirely from the inspection metadata, independently of the model.
fn selected<'a>(
    source: &'a str,
    report: &SpannedInspection,
    amount: u64,
    volume: u64,
    enterprise: bool,
) -> &'a str {
    let leaves: Vec<_> = report
        .expressions
        .iter()
        .filter(|e| {
            e.kind == "literal" && matches!(text(source, e), "11" | "12" | "13" | "14" | "15")
        })
        .filter(|e| {
            e.guards.iter().all(|g| {
                let value = match text(source, &report.expressions[g.condition]) {
                    "enterprise && monthly_volume >= 100" => enterprise && volume >= 100,
                    "amount >= 40" => amount >= 40,
                    "amount > 40" => amount > 40,
                    "monthly_volume >= 18446744073709551615" => volume == u64::MAX,
                    unknown => panic!("unexpected condition {unknown}"),
                };
                value == g.required
            })
        })
        .map(|e| text(source, e))
        .collect();
    assert_eq!(
        leaves.len(),
        1,
        "{source} on {amount}, {volume}, {enterprise}"
    );
    leaves[0]
}

#[tokio::test]
async fn editing_the_second_of_two_identical_comparisons_only_changes_its_own_path() {
    let original = inspect_with_spans(SPEC, PROBE.as_bytes()).unwrap();
    let repeated: Vec<_> = original
        .expressions
        .iter()
        .filter(|e| text(PROBE, e) == "amount >= 40")
        .collect();
    assert_eq!(repeated.len(), 2);
    let site = &repeated[1].span;
    let mut edited = PROBE.to_owned();
    edited.replace_range(site.start.byte..site.end.byte, "amount > 40");
    let revised = inspect_with_spans(SPEC, edited.as_bytes()).unwrap();
    assert_ne!(
        original.inspection.source_sha256,
        revised.inspection.source_sha256
    );

    for (report, source) in [(&original, PROBE), (&revised, edited.as_str())] {
        let rhs = report
            .expressions
            .iter()
            .find(|e| e.threshold_index == Some(0))
            .unwrap();
        assert_eq!(text(source, rhs), "monthly_volume >= 100");
        assert_eq!(rhs.guards.len(), 1);
        assert!(rhs.guards[0].required);
        assert_eq!(
            text(source, &report.expressions[rhs.guards[0].condition]),
            "enterprise"
        );
        assert_eq!(
            report.inspection.thresholds[3].boundaries,
            [u64::MAX - 1, u64::MAX]
        );
    }
    assert_eq!(revised.inspection.thresholds[1].operator, ">=");
    assert_eq!(revised.inspection.thresholds[2].operator, ">");

    let mut visited = [BTreeSet::new(), BTreeSet::new()];
    for (amount, volume, enterprise, before, after) in [
        (40, 100, true, "11", "11"),
        (39, 101, true, "12", "12"),
        (u64::MAX, u64::MAX, true, "11", "11"),
        (41, 99, true, "13", "13"),
        (40, 99, true, "13", "15"),
        (40, u64::MAX, false, "13", "14"),
        (0, u64::MAX, false, "14", "14"),
        (0, u64::MAX - 1, false, "15", "15"),
        (0, 0, false, "15", "15"),
    ] {
        let point = replay(
            SPEC,
            PROBE.as_bytes(),
            edited.as_bytes(),
            &inputs(amount, volume, enterprise),
        )
        .await
        .unwrap();
        assert_eq!(point.observed, [before, after]);
        for (index, (source, report, field)) in [
            (PROBE, &original, "old_fee"),
            (edited.as_str(), &revised, "new_fee"),
        ]
        .into_iter()
        .enumerate()
        {
            let leaf = selected(source, report, amount, volume, enterprise);
            assert_eq!(point.observed[index], leaf);
            assert_eq!(point.evaluation.outputs[field].as_deref(), Some(leaf));
            visited[index].insert(leaf);
        }
    }
    for reached in visited {
        assert_eq!(reached, BTreeSet::from(["11", "12", "13", "14", "15"]));
    }
}

#[tokio::test]
async fn an_eager_scale_can_widen_the_largest_legal_product_without_truncating() {
    let candidate = b"pub fn fee_cents(amount:u64, monthly_volume:u64, enterprise:bool)->u64 {
        let k=if enterprise && monthly_volume > 0 {18446744073709551615} else {0};
        ((u128::from(amount) * k) / 18446744073709551615) as u64
    }";
    let inspection = inspect_with_spans(SPEC, candidate).unwrap();
    let product = inspection
        .expressions
        .iter()
        .find(|e| e.kind == "multiply")
        .unwrap();
    assert!(product.guards.is_empty());
    assert_eq!(product.scale_indices, [0, 1]);
    for (volume, enterprise, expected) in [(1, true, u64::MAX), (0, true, 0), (u64::MAX, false, 0)]
    {
        let point = replay(
            SPEC,
            PROBE.as_bytes(),
            candidate,
            &inputs(u64::MAX, volume, enterprise),
        )
        .await
        .unwrap();
        assert_eq!(point.observed[1], expected.to_string());
    }
}

#[tokio::test]
async fn a_guard_cannot_admit_a_partial_operation_even_in_an_unreachable_arm() {
    for body in [
        // The right operand of && is lazy. Partial arithmetic there is outside the grammar.
        "if enterprise && amount / monthly_volume > 0 { 1 } else { 0 }",
        // An eager local can fail before the conditional is ever evaluated.
        "let k = amount / monthly_volume; if enterprise { k } else { 0 }",
        "let k = amount + 1; if enterprise { k } else { 0 }",
        "if amount > 18446744073709551615 { ((u128::from(amount) * 2) / 1) as u64 } else { 0 }",
        "let k=if enterprise {1} else {2}; ((u128::from(amount) * k) / 1) as u64",
        "if enterprise { ((u128::from(amount) * 1) / 0) as u64 } else { 0 }",
    ] {
        let source = format!(
            "pub fn fee_cents(amount:u64, monthly_volume:u64, enterprise:bool)->u64 {{ {body} }}"
        );
        let diagnostic = inspect_with_spans(SPEC, source.as_bytes()).unwrap_err();
        let report = compare(SPEC, PROBE.as_bytes(), source.as_bytes(), 5000)
            .await
            .unwrap();
        assert_eq!(report.exit_code, 2, "{body}");
        assert_eq!(report.diagnostic, Some(format!("candidate:{diagnostic}")));
        assert!(report
            .results
            .iter()
            .all(|r| r.outcome == Outcome::Unsupported));
        assert!(report.model.is_none() && report.compiler.is_none() && report.report.is_none());
        assert!(report.replays.is_empty());
    }
}

#[test]
fn replacing_the_lowered_rhs_with_a_fault_distinguishes_lazy_and_eager_evaluation() {
    use parallax_engine::{eval::evaluate, ir::Model};
    use serde_json::json;

    // All admitted source predicates are total. Inject a fault only into
    // the model to make an accidental lowering to strict AND observable.
    let inspection = inspect_with_spans(SPEC, PROBE.as_bytes())
        .unwrap()
        .inspection;
    let mut lazy = json!(inspection.return_expression);
    let rhs = lazy.pointer_mut("/if/0/if/1").expect("lazy RHS");
    let fault = json!({"eq":[{"div":[{"u64":1},0]},{"u64":0}]});
    *rhs = fault.clone();
    let mut eager = lazy.clone();
    eager["if"][0] = json!({"and":[{"ref":"enterprise"},fault]});
    let model: Model = serde_json::from_value(json!({
        "version":1,
        "bindings":[{"name":"old_fee","value":lazy},{"name":"new_fee","value":eager}]
    }))
    .unwrap();
    let spec = serde_json::from_slice(SPEC).unwrap();
    let disabled = evaluate(&spec, &model, &inputs(0, 0, false)).unwrap();
    assert_eq!(disabled.outputs["old_fee"].as_deref(), Some("15"));
    assert_eq!(disabled.outputs["new_fee"], None);
    let enabled = evaluate(&spec, &model, &inputs(0, 0, true)).unwrap();
    assert_eq!(enabled.outputs["old_fee"], None);
    assert_eq!(enabled.outputs["new_fee"], None);
}
