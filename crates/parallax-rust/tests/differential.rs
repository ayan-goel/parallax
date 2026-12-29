//! Compare the lowering against the original fixture functions compiled by Cargo.

use parallax_engine::{eval::evaluate, ir::Specification};
use parallax_rust::compare;
use std::collections::BTreeMap;

#[path = "../../../examples/fees/after.rs"]
mod after;
#[path = "../../../examples/fees/before.rs"]
mod before;
#[path = "../../../examples/fees/branches.rs"]
mod branches;
#[path = "../../../examples/fees/equivalent.rs"]
mod equivalent;
#[path = "../../../examples/fees/threshold.rs"]
mod threshold;

const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");
const BASE: &[u8] = include_bytes!("../../../examples/fees/before.rs");

#[tokio::test]
async fn translated_model_agrees_with_original_functions_on_boundaries_and_seeded_inputs() {
    let spec: Specification = serde_json::from_slice(SPEC).unwrap();
    type Function = fn(u64, u64, bool) -> u64;
    let variants: [(&[u8], Function); 4] = [
        (
            include_bytes!("../../../examples/fees/after.rs"),
            after::fee_cents,
        ),
        (
            include_bytes!("../../../examples/fees/branches.rs"),
            branches::fee_cents,
        ),
        (
            include_bytes!("../../../examples/fees/equivalent.rs"),
            equivalent::fee_cents,
        ),
        (
            include_bytes!("../../../examples/fees/threshold.rs"),
            threshold::fee_cents,
        ),
    ];
    for (source, function) in variants {
        // Only the model is needed here. A zero budget keeps this test independent
        // of which particular SAT assignment the installed solver might choose.
        let model = compare(SPEC, BASE, source, 0).await.unwrap().model.unwrap();
        let check = |amount: u64, volume: u64, enterprise: bool| {
            let inputs = BTreeMap::from([
                ("amount".into(), amount.to_string()),
                ("monthly_volume".into(), volume.to_string()),
                ("enterprise".into(), enterprise.to_string()),
            ]);
            let result = evaluate(&spec, &model, &inputs).unwrap();
            assert_eq!(
                result.outputs["old_fee"],
                Some(before::fee_cents(amount, volume, enterprise).to_string())
            );
            assert_eq!(
                result.outputs["new_fee"],
                Some(function(amount, volume, enterprise).to_string())
            );
        };
        for amount in [0, 1, 34, 35, 39, 40, 41, 10000, u64::MAX] {
            for volume in [0, 99_999_999, 100_000_000, 100_000_001, u64::MAX] {
                for enterprise in [true, false] {
                    check(amount, volume, enterprise);
                }
            }
        }

        // The fixed seed makes failures reproducible across builds. The explicit
        // boundary grid above exercises exact thresholds absent from random trials.
        let mut state = 20261229u64;
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            state
        };
        for _ in 0..2048 {
            check(next(), next(), next() >> 63 == 1);
        }
    }
}

#[tokio::test]
async fn else_if_can_return_a_full_width_parameter_in_compiled_replay() {
    // Exercise the middle arm directly. This synthetic calculation checks
    // translation only and makes no claim about satisfying the fee policy.
    let source = b"pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
        if enterprise { 0 } else if amount > 100 { monthly_volume } else { amount }
    }";
    let inputs = BTreeMap::from([
        ("amount".into(), "101".into()),
        ("monthly_volume".into(), u64::MAX.to_string()),
        ("enterprise".into(), "false".into()),
    ]);
    let point = parallax_rust::replay(SPEC, BASE, source, &inputs)
        .await
        .unwrap();
    assert_eq!(point.observed[1], u64::MAX.to_string());
    assert_eq!(
        point.evaluation.outputs["new_fee"],
        Some(u64::MAX.to_string())
    );
}
