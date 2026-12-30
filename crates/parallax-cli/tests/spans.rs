use serde_json::Value;
use std::{path::Path, process::Command};

#[test]
fn source_regions_select_the_right_branch_without_changing_v1() {
    let run = |extra: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_parallax"))
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fees"))
            .args([
                "inspect-rust",
                "--spec",
                "spec.json",
                "--source",
                "branches.rs",
            ])
            .args(extra)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let mut current = run(&["--spans"]);
    assert_eq!(current["version"], 2);
    let expressions = current
        .as_object_mut()
        .unwrap()
        .remove("expressions")
        .unwrap();
    current["version"] = 1.into();
    assert_eq!(current, run(&[]));
    let source = include_str!("../../../examples/fees/branches.rs");
    let products: Vec<_> = expressions
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == "multiply")
        .collect();
    assert_eq!(products.len(), 2);
    for (expr, expected, guards) in [
        (products[0], "250", vec![true, true]),
        (products[1], "290", vec![false]),
    ] {
        let offset = |pos: &str| expr["span"][pos]["byte"].as_u64().unwrap() as usize;
        assert!(source[offset("start")..offset("end")].ends_with(expected));
        let actual: Vec<_> = expr["guards"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| g["required"].as_bool().unwrap())
            .collect();
        assert_eq!(actual, guards);
    }
}
