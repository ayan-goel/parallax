//! Guard references and locations must resolve against the supplied source,
//! even after edits that leave all translated expressions unchanged.

use parallax_rust::inspect::{inspect, inspect_with_spans, Expression, SpannedInspection};

const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");
const BRANCHES: &str = include_str!("../../../examples/fees/branches.rs");
const FACTOR: &str = include_str!("../../../examples/fees/after.rs");

fn slice<'a>(source: &'a str, expr: &Expression) -> &'a str {
    &source[expr.span.start.byte..expr.span.end.byte]
}

fn walk(source: &str) -> SpannedInspection {
    let report = inspect_with_spans(SPEC, source.as_bytes()).unwrap();
    for (index, expr) in report.expressions.iter().enumerate() {
        assert_eq!(index, expr.id);
        assert!(!slice(source, expr).is_empty());
        assert!(expr.guards.iter().all(|guard| guard.condition < index));
        for pos in [&expr.span.start, &expr.span.end] {
            let prefix = &source[..pos.byte];
            assert_eq!(pos.line, 1 + prefix.matches('\n').count());
            assert_eq!(
                pos.column,
                1 + prefix.rsplit('\n').next().unwrap().chars().count()
            );
        }
    }
    report
}

fn path<'a>(
    source: &'a str,
    report: &SpannedInspection,
    expr: &Expression,
) -> Vec<(&'a str, bool)> {
    expr.guards
        .iter()
        .map(|guard| {
            (
                slice(source, &report.expressions[guard.condition]),
                guard.required,
            )
        })
        .collect()
}

#[test]
fn nested_branch_guards_distinguish_lazy_and_and_alternatives() {
    let report = walk(BRANCHES);
    let guard = "enterprise && monthly_volume > 100_000_000";
    let mut comparisons = report.expressions.iter().filter(|e| e.kind == "comparison");
    let first = comparisons.next().unwrap();
    assert_eq!(slice(BRANCHES, first), "monthly_volume > 100_000_000");
    assert_eq!(first.threshold_index, Some(0));
    assert_eq!(path(BRANCHES, &report, first), [("enterprise", true)]);
    let second = comparisons.next().unwrap();
    assert_eq!(second.threshold_index, Some(1));
    assert_eq!(slice(BRANCHES, second), "amount >= 40");
    assert_eq!(path(BRANCHES, &report, second), [(guard, true)]);
    let mut products = report.expressions.iter().filter(|e| e.kind == "multiply");
    let first = products.next().unwrap();
    let second = products.next().unwrap();
    assert_eq!(slice(BRANCHES, first), "u128::from(amount) * 250");
    assert_eq!(first.scale_indices, [0]);
    assert_eq!(
        path(BRANCHES, &report, first),
        [(guard, true), ("amount >= 40", true)]
    );
    assert_eq!(path(BRANCHES, &report, second), [(guard, false)]);
    assert_eq!(second.scale_indices, [1]);
    let zero = report
        .expressions
        .iter()
        .find(|e| slice(BRANCHES, e) == "0")
        .unwrap();
    assert_eq!(
        path(BRANCHES, &report, zero),
        [(guard, true), ("amount >= 40", false)]
    );
}

#[test]
fn comments_and_operator_edits_shift_exact_ranges() {
    let edited = BRANCHES
        .replace("if amount >= 40", "// λ: > *\n\tif amount > 40")
        .replace('\n', "\r\n");
    let original = walk(BRANCHES);
    let updated = walk(&edited);
    assert_ne!(
        original.inspection.source_sha256,
        updated.inspection.source_sha256
    );
    let comparison = updated
        .expressions
        .iter()
        .find(|e| e.threshold_index == Some(1))
        .unwrap();
    assert_eq!(slice(&edited, comparison), "amount > 40");
    assert_eq!(
        (comparison.span.start.line, comparison.span.start.column),
        (5, 5)
    );
    assert_eq!(updated.inspection.thresholds[1].operator, ">");
    let product = updated
        .expressions
        .iter()
        .find(|e| e.scale_indices == [0])
        .unwrap();
    assert_eq!(path(&edited, &updated, product)[1], ("amount > 40", true));
}

#[test]
fn identical_thresholds_and_else_if_arms_remain_distinct() {
    let source = "pub fn f(amount:u64, monthly_volume:u64, enterprise:bool)->u64 {
        if amount > 1 {amount} else if amount > 1 {amount} else {0}
    }";
    let report = walk(source);
    let mut comparisons = report.expressions.iter().filter(|e| e.kind == "comparison");
    let first = comparisons.next().unwrap();
    let second = comparisons.next().unwrap();
    assert_ne!(first.span.start.byte, second.span.start.byte);
    assert_eq!(second.guards[0].condition, first.id);
    assert!(!second.guards[0].required);
    let zero = report.expressions.last().unwrap();
    assert_eq!(
        path(source, &report, zero),
        [("amount > 1", false), ("amount > 1", false)]
    );
}

#[test]
fn local_choice_has_two_scales_but_one_unconditional_product() {
    let report = walk(FACTOR);
    let mut products = report.expressions.iter().filter(|e| e.kind == "multiply");
    let product = products.next().unwrap();
    assert!(products.next().is_none());
    assert!(product.guards.is_empty());
    assert_eq!(product.scale_indices, [0, 1]);
    assert_eq!(slice(FACTOR, product), "u128::from(amount) * bps");
    let literal = report
        .expressions
        .iter()
        .find(|e| slice(FACTOR, e) == "250")
        .unwrap();
    assert_eq!(
        path(FACTOR, &report, literal),
        [("enterprise && monthly_volume > 100_000_000", true)]
    );
}

#[test]
fn v2_preserves_the_v1_payload_and_rejection_boundary() {
    let v1 = serde_json::to_value(inspect(SPEC, FACTOR.as_bytes()).unwrap()).unwrap();
    let mut v2 = serde_json::to_value(walk(FACTOR)).unwrap();
    assert_eq!(v2["version"], 2);
    v2.as_object_mut().unwrap().remove("expressions").unwrap();
    v2["version"] = 1.into();
    assert_eq!(v2, v1);
    let lossy = BRANCHES.replace("* 250", "* 20_000");
    let bytes = lossy.as_bytes();
    assert_eq!(
        inspect_with_spans(SPEC, bytes).unwrap_err(),
        inspect(SPEC, bytes).unwrap_err()
    );
}
