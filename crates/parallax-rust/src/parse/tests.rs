use super::*;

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
