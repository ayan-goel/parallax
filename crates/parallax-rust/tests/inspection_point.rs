//! Keep the physical site order independent of whether Rust evaluated a term.
use parallax_rust::inspect::inspect_at;
use serde_json::{json, Value};
use std::collections::BTreeMap;

const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");

macro_rules! probe {
    ($function:item) => {
        const SOURCE: &[u8] = stringify!($function).as_bytes();
        $function
    };
}

probe!(
    pub fn fee_cents(_amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
        if !enterprise || _amount == 0 || monthly_volume <= 100 || _amount > 40 {
            if _amount >= 40 {
                _amount
            } else {
                0
            }
        } else if _amount >= 40 && monthly_volume != 101 && _amount < 100 {
            1
        } else {
            2
        }
    }
);

#[test]
fn repeated_comparisons_and_all_six_operators_match_compiled_branches() {
    for amount in [0, 1, 39, 40, 41, u64::MAX] {
        for volume in [0, 99, 100, 101, 102, u64::MAX] {
            for flag in [false, true] {
                let inputs = BTreeMap::from([
                    ("amount".into(), amount.to_string()),
                    ("monthly_volume".into(), volume.to_string()),
                    ("enterprise".into(), flag.to_string()),
                ]);
                let point = inspect_at(SPEC, SOURCE, &inputs).unwrap().point;
                let first = !flag || amount == 0 || volume <= 100 || amount > 40;
                assert_eq!(
                    point.threshold_results,
                    [
                        flag.then_some(amount == 0),
                        (flag && amount != 0).then_some(volume <= 100),
                        (flag && amount != 0 && volume > 100).then_some(amount > 40),
                        first.then_some(amount >= 40),
                        (!first).then_some(amount >= 40),
                        (!first && amount >= 40).then_some(volume != 101),
                        (!first && amount >= 40 && volume != 101).then_some(amount < 100),
                    ]
                );
                assert_eq!(point.scale_index, None);
                assert_eq!(point.output, fee_cents(amount, volume, flag).to_string());
            }
        }
    }
}

#[test]
fn synthetic_output_cannot_shadow_an_input_and_source_policy_is_not_evaluated() {
    let mut spec: Value = serde_json::from_slice(SPEC).unwrap();
    spec["inputs"][0]["name"] = json!("__inspection");
    let source=b"pub fn fit(__inspection:u64, _monthly_volume:u64, _enterprise:bool)->u64 { __inspection }";
    let inputs = BTreeMap::from([
        ("__inspection".into(), "18446744073709551615".into()),
        ("monthly_volume".into(), "0".into()),
        ("enterprise".into(), "false".into()),
    ]);
    let doc = inspect_at(&serde_json::to_vec(&spec).unwrap(), source, &inputs).unwrap();
    assert!(doc.point.threshold_results.is_empty());
    assert_eq!(doc.point.output, u64::MAX.to_string());
    assert!(!doc.source.inspection.release_authority);
}
