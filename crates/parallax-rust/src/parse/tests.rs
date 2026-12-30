use super::*;
use serde_json::json;

const GOOD: &[u8] = include_bytes!("../../../../examples/fees/after.rs");
fn parse(s: &[u8]) -> std::result::Result<Function, String> {
    let spec: parallax_engine::ir::Specification =
        serde_json::from_slice(include_bytes!("../../../../examples/fees/spec.json")).unwrap();
    translate(s, &spec.inputs)
}

#[test]
fn confined_grammar() {
    let parsed = parse(GOOD).unwrap();
    assert_eq!(parsed.name, "fee_cents");
    assert_eq!(parsed.start_line, 1);
    assert_eq!(parsed.end_line, 8);
    assert_eq!(
        parse(parsed.tokens.as_bytes()).unwrap().tokens,
        parsed.tokens
    );
    assert!(matches!(parsed.value, Expr::If(..)));
    let good = std::str::from_utf8(GOOD).unwrap();
    for (source, edit) in [
        ("250", "250; 0"),
        ("250", "250u64"),
        ("250", "call()"),
        ("250", "include!(\"input\")"),
        ("250", "0x20"),
        ("let bps", "let mut bps"),
        ("let bps", "unused(); let bps"),
        ("290", "10001"),
        ("10_000", "0"),
        ("as u64", "as u64; 0"),
        ("as u64", "as u64 } fn second() {"),
        ("pub fn", "#[some_attr] pub fn"),
        ("amount: u64", "other: u64"),
        ("u128::from(amount)", "amount"),
        ("u128::from(amount)", "u128::from(amount, other)"),
        ("monthly_volume >", "missing >"),
        ("enterprise &&", "amount &&"),
        ("* bps", "* amount"),
    ] {
        assert!(
            parse(good.replace(source, edit).as_bytes()).is_err(),
            "{edit}"
        );
    }
}

fn expression(body: &str) -> std::result::Result<Function, String> {
    let source = format!(
        "pub fn price(amount: u64, _monthly_volume: u64, enterprise: bool) -> u64 {{ {body} }}"
    );
    parse(source.as_bytes())
}

#[test]
fn branches_preserve_their_conditions_and_resolve_parameter_names() {
    let value = expression("_monthly_volume").unwrap().value;
    assert_eq!(json!(value), json!({"ref":"monthly_volume"}));
    let function = expression(
        "if enterprise && _monthly_volume >= 100 {
            if amount > 50 { amount } else { 0 }
        } else if amount >= 1 {
            ((u128::from(_monthly_volume) * 3) / 4) as u64
        } else { _monthly_volume }",
    )
    .unwrap();
    let flag = json!({"ref":"enterprise"});
    let volume = json!({"ref":"monthly_volume"});
    let amount = json!({"ref":"amount"});
    let lower = json!({"lt":[{"u64":50},amount]});
    let upper = json!({"if":[flag, {"le":[{"u64":100},volume]}, {"bool":false}]});
    let scale = json!({"narrow":{"div":[{"mul":[{"wide":volume},3]},4]}});
    assert_eq!(
        json!(function.value),
        json!({"if":[upper,
            {"if":[lower,amount,{"u64":0}]},
            {"if":[{"le":[{"u64":1},amount]},scale,volume]}
        ]})
    );
    assert_eq!(
        parse(function.tokens.as_bytes()).unwrap().tokens,
        function.tokens
    );
}

#[test]
fn every_branch_must_be_complete_well_typed_and_lossless_even_if_dead() {
    for body in [
        "enterprise",
        "monthly_volume",
        "if enterprise { amount }",
        "if amount { 0 } else { 1 }",
        "if enterprise >= 1 { 0 } else { 1 }",
        "if amount > _monthly_volume { 0 } else { 1 }",
        "if enterprise { amount } else if enterprise { 1 }",
        "if enterprise { if enterprise { amount } } else { 1 }",
        "if enterprise { amount } else { enterprise }",
        "if enterprise { monthly_volume } else { amount }",
        "if enterprise { amount; 0 } else { 0 }",
        "if enterprise { 0 } else { amount 1 }",
        "if enterprise { amount } else { 0 } 1",
        "if enterprise { 0 } else if enterprise { call() } else { 0 }",
        "if enterprise { let k = if enterprise { 1 } else { 0 };
            ((u128::from(amount) * k) / 2) as u64 } else { 0 }",
        "if enterprise { amount } else if enterprise {
            ((u128::from(amount) * 2) / 1) as u64 } else { 0 }",
        "if enterprise { amount } else if enterprise {
            ((u128::from(amount) * 0) / 0) as u64 } else { 0 }",
        "let k = if enterprise { 1 } else if enterprise { 0 } else { 2 };
            ((u128::from(amount) * k) / 2) as u64",
    ] {
        assert!(expression(body).is_err(), "{body}");
    }
}

#[test]
fn bound_if_depth_per_path_including_unbraced_else_if_chains() {
    // The final else must be a block, while intermediate else-if clauses
    // add no delimiter nesting and must still count toward the path limit.
    let chain = |n| format!("{}{{ amount }}", "if enterprise { 0 } else ".repeat(n));
    assert!(expression(&chain(8)).is_ok());
    assert!(expression(&chain(9)).is_err());
    let siblings = |n| format!("if enterprise {{ {} }} else {{ {} }}", chain(n), chain(7));
    assert!(expression(&siblings(7)).is_ok());
    assert!(expression(&siblings(8)).is_err());
}

#[test]
fn compatibility_grammar_excludes_each_new_operation_independently() {
    let spec: parallax_engine::ir::Specification =
        serde_json::from_slice(include_bytes!("../../../../examples/fees/spec.json")).unwrap();
    for condition in [
        "!enterprise",
        "enterprise || amount > 0",
        "amount < 1",
        "amount <= 1",
        "amount == 1",
        "amount != 1",
    ] {
        let source = format!(
            "pub fn price(amount: u64, _monthly_volume: u64, enterprise: bool) -> u64 {{
                 if {condition} {{ amount }} else {{ 0 }}
             }}"
        );
        assert!(parse(source.as_bytes()).is_ok(), "{condition}");
        assert!(
            translate_with(source.as_bytes(), &spec.inputs, Grammar::Branches).is_err(),
            "{condition}"
        );
    }
}
