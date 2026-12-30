//! Compare the restricted translation with Cargo's compiled predicates. The fee
//! manifest supplies a common signature only. Numbered results mark branch paths.

use std::collections::BTreeMap;

use parallax_engine::{
    eval::evaluate,
    ir::{Model, Specification},
    policy::Outcome,
};
use parallax_rust::compare;
use serde_json::json;

const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");

// Keep the exact function tokens together with the code that Cargo compiles.
// This also avoids spawning a compiler for every seeded assignment.
macro_rules! probe {
    ($name:ident, $function:item) => {
        mod $name {
            pub const SOURCE: &[u8] = stringify!($function).as_bytes();
            $function
        }
    };
}

probe!(
    direct,
    pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
        if !enterprise {
            if amount < 40 {
                1
            } else if amount <= 40 {
                2
            } else if amount == 18_446_744_073_709_551_615 {
                3
            } else {
                4
            }
        } else if monthly_volume != 0 {
            5
        } else {
            6
        }
    }
);

probe!(
    disjunction,
    pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
        if enterprise || amount == 0 {
            11
        } else if !enterprise && monthly_volume != 100_000_000 {
            12
        } else {
            13
        }
    }
);

probe!(
    conjunction,
    pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
        if !enterprise && monthly_volume >= 100_000_000 {
            21
        } else if enterprise && amount > 40 {
            22
        } else {
            23
        }
    }
);

probe!(
    factor,
    pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
        let rate = if !enterprise || monthly_volume <= 100_000_000 {
            290
        } else {
            250
        };
        ((u128::from(amount) * rate) / 10_000) as u64
    }
);

fn inputs(amount: u64, volume: u64, enterprise: bool) -> BTreeMap<String, String> {
    BTreeMap::from([
        ("amount".into(), amount.to_string()),
        ("monthly_volume".into(), volume.to_string()),
        ("enterprise".into(), enterprise.to_string()),
    ])
}

async fn translate(base: &[u8], candidate: &[u8]) -> Model {
    // This comparison needs only the translation, independent of solver choices.
    let result = compare(SPEC, base, candidate, 0).await.unwrap();
    result
        .model
        .unwrap_or_else(|| panic!("{:?}", result.diagnostic))
}

#[tokio::test]
async fn compiled_predicates_agree_at_boundaries_and_seeded_points() {
    let spec: Specification = serde_json::from_slice(SPEC).unwrap();
    let first = translate(direct::SOURCE, disjunction::SOURCE).await;
    let second = translate(conjunction::SOURCE, factor::SOURCE).await;

    let check = |amount, volume, enabled| {
        let args = inputs(amount, volume, enabled);
        let pair = |model: &Model, old: u64, new: u64| {
            let result = evaluate(&spec, model, &args).unwrap();
            assert_eq!(result.outputs["old_fee"], Some(old.to_string()), "{args:?}");
            assert_eq!(result.outputs["new_fee"], Some(new.to_string()), "{args:?}");
        };
        pair(
            &first,
            direct::fee_cents(amount, volume, enabled),
            disjunction::fee_cents(amount, volume, enabled),
        );
        pair(
            &second,
            conjunction::fee_cents(amount, volume, enabled),
            factor::fee_cents(amount, volume, enabled),
        );
    };
    for amount in [0, 1, 34, 35, 39, 40, 41, 10_000, u64::MAX - 1, u64::MAX] {
        for volume in [0, 1, 99_999_999, 100_000_000, 100_000_001, u64::MAX] {
            for enabled in [false, true] {
                check(amount, volume, enabled);
            }
        }
    }
    let mut state = 20261230u64;
    let mut next = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        state
    };
    for _ in 0..2048 {
        check(next(), next(), next() >> 63 == 1);
    }
}

#[tokio::test]
async fn disjunction_skips_a_partial_right_operand_only_when_left_is_true() {
    let spec = serde_json::from_slice(SPEC).unwrap();
    let pair = translate(disjunction::SOURCE, disjunction::SOURCE).await;
    // Accepted Rust conditions are total. Inject a model-only fault to reveal
    // the evaluation order and compare against the engine's strict OR.
    let mut edited = json!(pair);
    let fault = json!({"eq":[{"div":[{"u64":1},0]},{"u64":0}]});
    let condition = &mut edited["bindings"][0]["value"]["if"][0];
    assert_eq!(
        *condition,
        json!({"if":[{"ref":"enterprise"},{"bool":true},
        {"eq":[{"ref":"amount"},{"u64":0}]}]})
    );
    condition["if"][2] = fault.clone();
    edited["bindings"][1]["value"]["if"][0] = json!({"or":[{"ref":"enterprise"},fault]});
    let model = serde_json::from_value(edited).unwrap();
    for enabled in [false, true] {
        let result = evaluate(&spec, &model, &inputs(0, 0, enabled)).unwrap();
        assert_eq!(
            result.outputs["old_fee"].as_deref(),
            enabled.then_some("11")
        );
        assert_eq!(result.outputs["new_fee"], None);
    }
}

// These probes compile only as part of the test. Parallax must reject all
// three before building a harness or issuing a solver query.
probe!(
    lazy_division,
    pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
        if enterprise || amount / monthly_volume == 0 {
            1
        } else {
            2
        }
    }
);

probe!(
    eager_division,
    pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
        let quotient = amount / monthly_volume;
        if enterprise || quotient == 0 {
            1
        } else {
            2
        }
    }
);

probe!(
    truncating_scale,
    pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
        let rate = if !enterprise || monthly_volume == 0 {
            1
        } else {
            3
        };
        ((u128::from(amount) * rate) / 2) as u64
    }
);

#[tokio::test]
async fn reject_sources_with_observable_partial_arithmetic_or_truncation() {
    use std::panic::catch_unwind;

    assert_eq!(lazy_division::fee_cents(1, 0, true), 1);
    assert!(catch_unwind(|| lazy_division::fee_cents(1, 0, false)).is_err());
    assert!(catch_unwind(|| eager_division::fee_cents(1, 0, true)).is_err());

    let wide = u128::from(u64::MAX) * 3 / 2;
    let narrowed = truncating_scale::fee_cents(u64::MAX, 1, true);
    assert_eq!(wide - u128::from(narrowed), 1u128 << 64);

    for candidate in [
        lazy_division::SOURCE,
        eager_division::SOURCE,
        truncating_scale::SOURCE,
    ] {
        let result = compare(SPEC, direct::SOURCE, candidate, 5000)
            .await
            .unwrap();
        assert_eq!(result.exit_code, 2);
        assert!(result.diagnostic.unwrap().starts_with("candidate:"));
        assert!(result
            .results
            .iter()
            .all(|r| r.outcome == Outcome::Unsupported));
        assert!(result.model.is_none() && result.report.is_none());
        assert!(result.compiler.is_none() && result.replays.is_empty());
    }
}
