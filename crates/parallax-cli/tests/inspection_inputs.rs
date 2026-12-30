//! Input-specific inspection stays offline and distinguishes skipped from false.
use serde_json::{json, Value};
use std::{path::Path, process::Command};

fn inspect(source: &str, inputs: &str, exit: i32) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_parallax"))
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fees"))
        .env("PATH", "")
        .args([
            "inspect-rust",
            "--spec",
            "spec.json",
            "--source",
            source,
            "--inputs",
            inputs,
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(exit),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    if exit != 0 {
        assert!(out.stdout.is_empty());
        return Value::Null;
    }
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(result["target"], "restricted_rust_inspection");
    assert_eq!(result["version"], 3);
    assert_eq!(result["release_authority"], false);
    assert!(result["expressions"].is_array());
    result
}

#[test]
fn both_lazy_prefixes_and_unselected_branches_stay_visible() {
    let check = |amount: u64, volume: u64, enterprise: bool| {
        let inputs = json!({"amount":amount.to_string(),"monthly_volume":volume.to_string(),"enterprise":enterprise.to_string()});
        let doc = inspect("chained.rs", &inputs.to_string(), 0);
        assert_eq!(doc["point"]["inputs"], inputs);
        doc["point"].clone()
    };
    for (amount, volume, flag, thresholds, scale, expected) in [
        (
            10000,
            100000001,
            false,
            json!([null, null, null]),
            json!(0),
            "290",
        ),
        (
            10000,
            100000000,
            true,
            json!([false, null, true]),
            json!(0),
            "290",
        ),
        (
            39,
            100000001,
            true,
            json!([true, true, null]),
            Value::Null,
            "0",
        ),
        (
            40,
            100000001,
            true,
            json!([true, false, false]),
            json!(1),
            "1",
        ),
        (
            u64::MAX,
            u64::MAX,
            true,
            json!([true, false, false]),
            json!(1),
            "461168601842738790",
        ),
    ] {
        let point = check(amount, volume, flag);
        assert_eq!(point["threshold_results"], thresholds);
        assert_eq!(point["scale_index"], scale);
        assert_eq!(point["output"], expected);
    }
}

#[test]
fn conditional_factor_and_nested_branch_select_different_scale_indices() {
    let inputs = r#"{"amount":"00040","monthly_volume":"100000001","enterprise":"true"}"#;
    let local = inspect("exclusions.rs", inputs, 0);
    assert_eq!(local["point"]["inputs"]["amount"], "40");
    assert_eq!(local["point"]["scale_index"], 1);
    assert_eq!(local["point"]["threshold_results"], json!([false]));
    let nested = inspect("branches.rs", inputs, 0);
    assert_eq!(nested["point"]["scale_index"], 0);
    assert_eq!(nested["point"]["threshold_results"], json!([true, true]));
    assert_eq!(local["point"]["output"], nested["point"]["output"]);
}

#[test]
fn reject_unknown_duplicate_missing_or_non_string_inputs() {
    for input in [
        r#"{"amount":"1","amount":"2","monthly_volume":"1","enterprise":"true"}"#,
        r#"{"amount":"1","\u0061mount":"1","monthly_volume":"1","enterprise":"true"}"#,
        r#"{"amount":"1","monthly_volume":"1","enterprise":true}"#,
        r#"{"amount":"1","monthly_volume":"1","enterprise":"1"}"#,
        r#"{"amount":"18446744073709551616","monthly_volume":"1","enterprise":"true"}"#,
        r#"{"amount":"1","monthly_volume":"1"}"#,
        r#"{"amount":"1","monthly_volume":"1","other":"false"}"#,
        r#"{"amount":"1","monthly_volume":"1","enterprise":"true","extra":"1"}"#,
        "null",
        "[]",
        "{",
    ] {
        inspect("chained.rs", input, 2);
    }
    inspect(
        "unsupported.rs",
        r#"{"amount":"1","monthly_volume":"1","enterprise":"true"}"#,
        2,
    );
}
