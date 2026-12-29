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
