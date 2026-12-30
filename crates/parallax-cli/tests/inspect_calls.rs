//! Graph wiring is compared to the selected function without executing it.
use serde_json::{json, Value};
use std::{fs, process::Command};

const SOURCE: &str = include_str!("../../../examples/graph/caller.rs");
const GRAPH: &str = include_str!("../../../examples/graph/payment.json");

fn run(source: &str, graph: &str, exit: i32) -> Value {
    let work = tempfile::tempdir().unwrap();
    fs::write(work.path().join("caller.rs"), source).unwrap();
    fs::write(work.path().join("graph.json"), graph).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_parallax"))
        .current_dir(work.path())
        .env("PATH", "")
        .args([
            "inspect-calls",
            "--source",
            "caller.rs",
            "--graph",
            "graph.json",
        ])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(exit),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(report["version"], 1);
    assert_eq!(report["target"], "rust_call_inspection");
    assert_eq!(report["release_authority"], false);
    assert_eq!(report["exit_code"], exit);
    assert_eq!(report["matches"], exit == 0);
    assert_eq!(report["full_check_required"], true);
    report
}

#[test]
fn compare_the_payment_diamond_in_physical_source_order() {
    let report = run(SOURCE, GRAPH, 0);
    assert_eq!(report["function"], "split_payment");
    assert_eq!(report["returned"], "combined");
    assert_eq!(report["calls"].as_array().unwrap().len(), 4);
    assert_eq!(report["calls"][0]["contract"], "CAP");
    assert_eq!(report["calls"][3]["line"], 5);
    assert_eq!(
        report["calls"][3]["arguments"],
        json!(["merchant", "reserve"])
    );
    assert_eq!(
        report["edges"],
        json!([
            ["capped", "merchant"],
            ["capped", "reserve"],
            ["merchant", "combined"],
            ["reserve", "combined"]
        ])
    );
    assert_eq!(report["differences"], json!([]));
    let reordered = SOURCE.replace(
        "    let merchant = MERCHANT(capped);\n    let reserve = RESERVE(capped);",
        "    let reserve = RESERVE(capped);\n    let merchant = MERCHANT(capped);",
    );
    let other = run(&reordered, GRAPH, 0);
    assert_eq!(other["calls"][1]["name"], "reserve");
    assert_ne!(report["source_sha256"], other["source_sha256"]);
    assert_eq!(report["graph_sha256"], other["graph_sha256"]);
}

#[test]
fn preserve_argument_order_and_flag_extra_missing_and_retargeted_calls() {
    let named = SOURCE.replace(
        "SUM(merchant, reserve)",
        "let combined = SUM(merchant, reserve);\n    combined",
    );
    assert_eq!(run(&named, GRAPH, 0)["implicit_return_site"], false);
    for (from, to, reason) in [
        (
            "SUM(merchant, reserve)",
            "SUM(reserve, merchant)",
            "arguments",
        ),
        ("RESERVE(capped)", "RESERVE(gross)", "arguments"),
        ("RESERVE(capped)", "MERCHANT(capped)", "contract"),
        ("    combined\n", "    reserve\n", "return"),
        (
            "    combined\n",
            "    let extra = CAP(gross);\n    combined\n",
            "extra",
        ),
        (
            "    let combined = SUM(merchant, reserve);\n    combined",
            "    merchant",
            "missing",
        ),
    ] {
        let source = named.replace(from, to);
        assert_ne!(source, named);
        let report = run(&source, GRAPH, 2);
        assert!(
            report["differences"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v["kind"] == reason),
            "{report}"
        );
    }
}

#[test]
fn reject_unknown_or_ambiguous_edges_without_a_partial_match() {
    for replacement in [
        "if gross > 0 { CAP(gross) } else { 0 }",
        "CAP(CAP(gross))",
        "CAP(gross, gross)",
        "g::CAP(gross)",
        "MISSING(gross)",
        "CAP(gross + 1)",
        "CAP(combined)",
        "CAP!(gross)",
        "CAP(gross); let capped = CAP(gross)",
        "CAP(gross); panic!()",
        "split_payment(gross)",
    ] {
        let report = run(&SOURCE.replace("CAP(gross)", replacement), GRAPH, 2);
        assert!(report["diagnostic"].is_string(), "{replacement}");
        assert!(report["calls"].is_null());
    }
    for source in [
        SOURCE.replace("gross: u64", "gross: bool"),
        SOURCE.replace("let capped", "let mut capped"),
        format!("{SOURCE} fn x() {{}}"),
        SOURCE.replace("pub fn", "unsafe fn"),
        " ".repeat(16385),
    ] {
        assert!(run(&source, GRAPH, 2)["calls"].is_null());
    }
    let mut graph: Value = serde_json::from_str(GRAPH).unwrap();
    graph["calls"][3]["arguments"][0] = json!("combined");
    assert!(run(SOURCE, &graph.to_string(), 2)["calls"].is_null());
}

#[test]
fn repeated_helper_keeps_both_call_sites_and_the_new_edge() {
    let mut graph: Value = serde_json::from_str(GRAPH).unwrap();
    let mut extra = graph["calls"][3].clone();
    extra["name"] = json!("second");
    extra["arguments"] = json!(["capped"]);
    graph["calls"].as_array_mut().unwrap().push(extra);
    graph["calls"][2]["arguments"][0] = json!("second");
    let source = SOURCE.replace(
        "let merchant = MERCHANT(capped);",
        "let second = CAP(capped); let merchant = MERCHANT(second);",
    );
    let report = run(&source, &graph.to_string(), 0);
    assert_eq!(report["calls"].as_array().unwrap().len(), 5);
    assert!(report["edges"]
        .as_array()
        .unwrap()
        .contains(&json!(["capped", "second"])));
}

#[test]
fn tail_call_has_an_explicitly_marked_graph_site_and_cannot_hide_duplicates() {
    let report = run(SOURCE, GRAPH, 0);
    assert_eq!(report["implicit_return_site"], true);
    assert_eq!(report["calls"][3]["name"], "combined");
    let swapped = SOURCE.replace("merchant, reserve", "reserve, merchant");
    assert_eq!(
        run(&swapped, GRAPH, 2)["differences"][0]["kind"],
        "arguments"
    );
    let duplicate = SOURCE.replace(
        "SUM(merchant, reserve)",
        "let combined = SUM(merchant, reserve); SUM(merchant, reserve)",
    );
    assert!(run(&duplicate, GRAPH, 2)["calls"].is_null());
}
