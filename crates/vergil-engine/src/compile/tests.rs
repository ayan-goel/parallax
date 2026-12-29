use super::*;

fn example() -> (Specification, Model) {
    (
        serde_json::from_str(include_str!("../../../../examples/fees/spec.json")).unwrap(),
        serde_json::from_str(include_str!("../../../../examples/fees/correct.json")).unwrap(),
    )
}

#[test]
fn all_five_claims_lower_against_the_declared_interface() {
    let (s, m) = example();
    let p = compile(&s, &m).unwrap();
    assert_eq!(p.outputs.len(), 2);
    assert_eq!(p.goals.len(), 5);
}

#[test]
fn cannot_define_the_reference_or_its_guard_with_candidate_values() {
    let (mut s, m) = example();
    s.requirements[0].when = Expr::Defined(Box::new(Expr::Ref("old_fee".into())));
    assert!(compile(&s, &m).unwrap_err().contains("FEE-01.when"));
    let (mut s, m) = example();
    s.definitions[0].value = Expr::Ref("eligible".into());
    assert!(compile(&s, &m).unwrap_err().contains("spec.definitions"));
}

#[test]
fn reject_duplicate_ids_and_shadowing() {
    let (mut s, m) = example();
    s.requirements[1].id = "FEE-01".into();
    assert!(compile(&s, &m).unwrap_err().contains("duplicate id"));
    let (s, mut m) = example();
    m.bindings[0].name = "amount".into();
    assert!(compile(&s, &m).unwrap_err().contains("duplicate name"));
}

#[test]
fn reject_sort_errors_unbound_names_and_unrecognized_fields() {
    let (s, mut m) = example();
    for expr in [
        Expr::Wide(Box::new(Expr::Bool(true))),
        Expr::Ref("new_fee".into()),
        Expr::Add(Box::new(Expr::U64(1)), Box::new(Expr::Bool(false))),
        Expr::If(
            Box::new(Expr::Bool(true)),
            Box::new(Expr::Bool(false)),
            Box::new(Expr::U64(1)),
        ),
    ] {
        m.bindings[0].value = expr;
        assert!(compile(&s, &m).unwrap_err().contains("model.bindings[0]"));
    }
    assert!(serde_json::from_str::<Model>(r#"{"version":1,"bindings":[],"skip":true}"#).is_err());
}
