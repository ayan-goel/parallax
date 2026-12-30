//! Physical locations and guards for every supported predicate operator.
use parallax_rust::inspect::{inspect, inspect_with_spans, Expression};

const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");

fn text<'a>(source: &'a str, expr: &Expression) -> &'a str {
    &source[expr.span.start.byte..expr.span.end.byte]
}

#[test]
fn comparisons_preserve_spelling_order_and_exact_operator_positions() {
    let source = "pub fn fee(_amount:u64,monthly_volume:u64,_enterprise:bool)->u64 {\r\n\
        // Skip these symbols: == != < > >= <= ! || && 🗺\r\n\
        \tif _amount!=0 { 1 } else if monthly_volume==9 { 2 }\r\n\
        \telse if _amount<=18446744073709551615 { 3 } else if _amount<9 { 4 }\r\n\
        \telse if _amount>9 { 5 } else if _amount>=9 { 6 } else { 7 }\r\n}";
    let v1 = inspect(SPEC, source.as_bytes()).unwrap();
    let v2 = inspect_with_spans(SPEC, source.as_bytes()).unwrap();
    assert_eq!(v1.dependencies, ["amount", "monthly_volume"]);
    assert_eq!(v1.thresholds.len(), 6);
    assert_eq!(v1.thresholds[0].boundaries, [0, 1]);
    assert_eq!(v1.thresholds[2].boundaries, [u64::MAX - 1, u64::MAX]);
    let operators = ["!=", "==", "<=", "<", ">", ">="];
    let mut sites = v2.expressions.iter().filter(|e| e.kind == "comparison");
    for (index, expected) in operators.iter().enumerate() {
        let fact = &v1.thresholds[index];
        assert_eq!(fact.operator, *expected);
        assert_eq!(
            fact.input,
            if index == 1 {
                "monthly_volume"
            } else {
                "amount"
            }
        );
        let line = source.lines().nth(fact.line - 1).unwrap();
        assert!(line[fact.column - 1..].starts_with(expected));
        let expr = sites.next().unwrap();
        assert_eq!(expr.threshold_index, Some(index));
        let name = if index == 1 {
            "monthly_volume"
        } else {
            "_amount"
        };
        assert_eq!(
            text(source, expr),
            format!("{name}{expected}{}", fact.value)
        );
        assert_eq!(expr.span.start.column + name.len(), fact.column);
        assert_eq!(expr.span.start.line, fact.line);
    }
    assert!(sites.next().is_none());
    assert!(!v2.expressions.iter().any(|e| e.kind == "not"));
}

#[test]
fn lazy_rhs_requires_the_correct_value_of_the_full_left_operand() {
    for (op, kind, required) in [("||", "or", false), ("&&", "and", true)] {
        for lhs in ["enterprise", "!enterprise"] {
            let condition = format!("{lhs}{op}monthly_volume!=42");
            let source = format!(
                "pub fn fee(amount:u64,monthly_volume:u64,enterprise:bool)->u64 {{
                 let factor=if {condition} {{ 250 }} else {{ 290 }};
                 ((u128::from(amount) * factor) / 10000) as u64
            }}"
            );
            let report = inspect_with_spans(SPEC, source.as_bytes()).unwrap();
            assert_eq!(
                report.inspection.dependencies,
                ["amount", "enterprise", "monthly_volume"]
            );
            assert_eq!(report.inspection.thresholds.len(), 1);
            let site = &report.inspection.thresholds[0];
            assert_eq!(site.operator, "!=");
            assert_eq!(site.boundaries, [41, 42, 43]);
            let find = |key: &str| {
                report
                    .expressions
                    .iter()
                    .find(|e| text(&source, e) == key)
                    .unwrap()
            };
            let left = find(lhs);
            assert_eq!(
                left.kind,
                if lhs.starts_with('!') {
                    "not"
                } else {
                    "reference"
                }
            );
            assert!(left.guards.is_empty());
            assert_eq!(find(&condition).kind, kind);
            let right = find("monthly_volume!=42");
            assert_eq!(right.threshold_index, Some(0));
            for e in [right, find("monthly_volume"), find("42")] {
                assert_eq!(e.guards.len(), 1);
                assert_eq!(e.guards[0].condition, left.id);
                assert_eq!(e.guards[0].required, required);
            }
            for (value, applies) in [("250", true), ("290", false)] {
                let branch = find(value);
                assert_eq!(branch.guards.len(), 1);
                assert_eq!(branch.guards[0].condition, find(&condition).id);
                assert_eq!(branch.guards[0].required, applies);
            }
            let scale = find("u128::from(amount) * factor");
            assert_eq!(scale.scale_indices, [0, 1]);
            assert!(scale.guards.is_empty());
        }
    }
}

#[test]
fn nested_or_rhs_keeps_outer_and_lazy_conditions_separate() {
    let source = "pub fn fee(amount:u64,monthly_volume:u64,enterprise:bool)->u64 {
        if !enterprise { amount }
        else if enterprise || monthly_volume == 0 { 89 }
        else { 5 }
    }";
    let report = inspect_with_spans(SPEC, source.as_bytes()).unwrap();
    let rhs = report
        .expressions
        .iter()
        .find(|e| e.kind == "comparison")
        .unwrap();
    let path: Vec<_> = rhs
        .guards
        .iter()
        .map(|g| (text(source, &report.expressions[g.condition]), g.required))
        .collect();
    assert_eq!(path, [("!enterprise", false), ("enterprise", false)]);
}
