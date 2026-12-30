use super::*;

#[path = "../../../../examples/fees/after.rs"]
mod after;
#[path = "../../../../examples/fees/before.rs"]
mod before;

fn fees() -> (Specification, Model) {
    (
        serde_json::from_str(include_str!("../../../../examples/fees/spec.json")).unwrap(),
        serde_json::from_str(include_str!("../../../../examples/fees/correct.json")).unwrap(),
    )
}

#[test]
fn golden_cases_and_fixed_seed_differential_arithmetic() {
    let (s, m) = fees();
    let p = compile(&s, &m).unwrap();
    let check = |amount: u64, volume: u64, enterprise: bool, old: u64, new: u64| {
        let result = replay(
            &s,
            &p,
            &[
                amount.to_string(),
                volume.to_string(),
                enterprise.to_string(),
            ],
        )
        .unwrap();
        // These separate Rust fixtures test agreement on concrete inputs.
        // They are never used to generate the universal proof.
        assert_eq!(before::fee_cents(amount, volume, enterprise), old);
        assert_eq!(after::fee_cents(amount, volume, enterprise), new);
        assert_eq!(result.outputs["old_fee"], Some(old.to_string()));
        assert_eq!(result.outputs["new_fee"], Some(new.to_string()));
        for check in result.checks.values() {
            assert!(
                check.when == Some(false)
                    || (check.when == Some(true) && check.assertion == Some(true))
            );
        }
    };
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../../../examples/fees/cases.json")).unwrap();
    for v in cases {
        let n = |key: &str| v[key].as_u64().unwrap();
        check(
            n("amount"),
            n("monthly_volume"),
            v["enterprise"].as_bool().unwrap(),
            n("old_fee"),
            n("new_fee"),
        );
    }

    // Fixed seed keeps failures reproducible. Force exact boundary volumes as
    // uniform random inputs almost never exercise the threshold itself.
    let mut seed = 20261229u64;
    let mut next = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        seed
    };
    for i in 0..2048 {
        let a = next();
        let v = match i % 4 {
            0 => 99_999_999,
            1 => 100_000_000,
            2 => 100_000_001,
            _ => next(),
        };
        let e = next() >> 63 == 1;
        let old = (u128::from(a) * 29 / 1000) as u64;
        check(
            a,
            v,
            e,
            old,
            if e && v > 100_000_000 { a / 40 } else { old },
        );
    }
}

#[test]
fn invalid_math_is_observable_except_in_unselected_branches() {
    let values = [
        Some(Value::Number(u64::MAX.into())),
        Some(Value::Number(1)),
        None,
        Some(Value::Bool(true)),
        Some(Value::Number(u128::MAX)),
    ];
    let eval = |op, ty| step(Node { op, ty }, &values, &[]);
    for op in [
        Op::Add(0, 1),
        Op::Sub(1, 0),
        Op::Div(1, 0),
        Op::Narrow(4),
        Op::Mul(0, 2),
    ] {
        assert!(eval(op, Type::U64).is_none());
    }
    assert!(eval(Op::Add(4, 1), Type::U128).is_none());
    assert!(eval(Op::If(3, 1, 2), Type::U64) == values[1]);
    assert!(eval(Op::Or(3, 2), Type::Bool).is_none());
    assert!(eval(Op::Defined(2), Type::Bool) == Some(Value::Bool(false)));
}

#[test]
fn invalid_witnesses_cannot_confirm_violations() {
    let (s, m) = fees();
    let p = compile(&s, &m).unwrap();
    for invalid in ["-1", "18446744073709551616", "1.0", ""] {
        assert!(replay(&s, &p, &[invalid.into(), "0".into(), "true".into()]).is_err());
    }
    assert!(replay(&s, &p, &[]).is_err());
    assert!(replay(&s, &p, &["1".into(), "0".into(), "1".into()]).is_err());
}

#[test]
fn prepared_batches_match_fresh_calls_across_boundaries_and_bad_inputs() {
    let (spec, model) = fees();
    let batch = Evaluator::new(&spec, &model).unwrap();
    let mut seed = 20261230u64;
    for index in 0..512 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let mut ordered = [
            seed.to_string(),
            (99_999_999 + index % 3).to_string(),
            (index % 2 == 0).to_string(),
        ];
        match index % 9 {
            0 => ordered[0] = "00035".into(),
            1 => ordered[0] = u64::MAX.to_string(),
            2 => ordered[0] = "18446744073709551616".into(),
            3 => ordered[2] = "1".into(),
            4 => ordered[1] = "-1".into(),
            _ => (),
        }
        let mut inputs: BTreeMap<_, _> = spec
            .inputs
            .iter()
            .map(|f| f.name.clone())
            .zip(ordered.iter().cloned())
            .collect();
        let expected = evaluate(&spec, &model, &inputs);
        assert_eq!(batch.ordered(&ordered), expected);
        assert_eq!(batch.evaluate(&inputs), expected);
        if index % 2 == 0 {
            inputs.remove("amount");
        }
        inputs.insert("extra".into(), "0".into());
        assert_eq!(batch.evaluate(&inputs), evaluate(&spec, &model, &inputs));
    }
    assert!(batch.ordered(&[]).is_err());
    let invalid = Model {
        version: 1,
        bindings: vec![],
    };
    assert!(Evaluator::new(&spec, &invalid).is_err());
}
