//! A retained name can conceal a changed contract even with valid examples.
use serde_json::{json, Value};
use std::{fs, process::Command};

const CONTEXT: &str = include_str!("../../../examples/agents/context.txt");
const DRAFT: &str = include_str!("../../../examples/agents/draft.json");

fn proposal() -> Value {
    serde_json::from_str(DRAFT).unwrap()
}

fn run(before: Value, after: Value, context: &str, solver: bool, timeout: u64, code: i32) -> Value {
    let dir = tempfile::tempdir().unwrap();
    for (name, value) in [("a", before), ("b", after)] {
        fs::write(dir.path().join(name), serde_json::to_vec(&value).unwrap()).unwrap();
    }
    fs::write(dir.path().join("old"), CONTEXT).unwrap();
    fs::write(dir.path().join("new"), context).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_parallax"));
    if !solver {
        command.env("PATH", "");
    }
    let output = command
        .current_dir(dir.path())
        .args([
            "compare-drafts",
            "--before",
            "a",
            "--after",
            "b",
            "--before-context",
            "old",
            "--after-context",
            "new",
            "--timeout-ms",
            &timeout.to_string(),
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    if output.stdout.is_empty() {
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("proposal"),
            "{output:?}"
        );
        return Value::Null;
    }
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["target"], "draft_comparison");
    assert_eq!(result["version"], 1);
    assert_eq!(result["exit_code"], code);
    assert_eq!(result["release_authority"], false);
    assert_eq!(result["review"]["timeout_ms"], timeout);
    assert!(result["review"]["claims"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["approval_retained"] == false));
    result
}

fn narrowed() -> Value {
    let mut draft = proposal();
    // Drop equality for enterprise customers and move both examples one cent down.
    draft["spec"]["definitions"][0]["value"]["and"][1] =
        json!({"le":[{"u64":100000000},{"ref":"monthly_volume"}]});
    for example in ["positive", "negative"] {
        draft["annotations"][0][example]["inputs"]["monthly_volume"] = json!("99999999");
    }
    draft
}

#[test]
fn retained_ids_and_passing_examples_cannot_hide_a_lost_boundary() {
    let report = run(proposal(), narrowed(), CONTEXT, true, 5000, 2);
    let claim = &report["review"]["claims"][0];
    assert_eq!(claim["changes"], json!(["guard"]));
    let check = &claim["checks"][1];
    assert_eq!(check["purpose"], "lost_coverage");
    assert_eq!(check["status"], "witness");
    assert_eq!(check["witness"]["inputs"]["monthly_volume"], "100000000");
    assert_eq!(check["witness"]["inputs"]["enterprise"], "true");
    assert_eq!(
        report["annotations"][0]["changes"],
        json!(["positive", "negative"])
    );
    assert_eq!(report["status"], "changed");
}

#[test]
fn compares_assumptions_and_citations_by_id_even_without_solver_work() {
    let mut next = proposal();
    next["annotations"].as_array_mut().unwrap().reverse();
    let same = run(proposal(), next.clone(), CONTEXT, false, 5000, 0);
    assert_eq!(same["status"], "unchanged");
    assert_ne!(
        same["before"]["proposal_sha256"],
        same["after"]["proposal_sha256"]
    );
    assert_eq!(same["review"]["exit_code"], 2);
    next["annotations"][1]["assumptions"][0] = json!("Assume no refunds.");
    next["annotations"][1]["source_lines"] = json!([2, 8]);
    let changed = run(proposal(), next, CONTEXT, false, 5000, 2);
    let row = &changed["annotations"][0];
    assert_eq!(row["id"], "FEE-01");
    assert_eq!(row["changes"], json!(["source_lines", "assumptions"]));
    assert_ne!(row["before"]["assumptions"], row["after"]["assumptions"]);
    let text = CONTEXT.replace("strictly exceeds", "equals or exceeds");
    let changed = run(proposal(), proposal(), &text, false, 5000, 2);
    assert_eq!(changed["context_changed"], true);
    assert_eq!(changed["annotations"][0]["changes"], json!(["citation"]));
    assert!(!changed.to_string().contains("equals or exceeds"));
}

#[test]
fn preserves_deleted_and_added_claims_and_flags_weaker_assertions() {
    let mut next = proposal();
    next["spec"]["requirements"][0]["assert"] = json!({"le":[{"ref":"old_fee"},{"ref":"new_fee"}]});
    next["spec"]["requirements"][1]["id"] = json!("OTHER");
    next["annotations"][1]["id"] = json!("OTHER");
    let report = run(proposal(), next, CONTEXT, true, 5000, 2);
    assert_eq!(
        report["review"]["claims"][0]["checks"][2]["status"],
        "witness"
    );
    assert_eq!(report["annotations"][1]["changes"], json!(["added"]));
    assert_eq!(report["annotations"][2]["changes"], json!(["deleted"]));
    assert_eq!(report["annotations"][2]["id"], "FEE-02");
}

#[test]
fn refuses_invalid_examples_on_either_side_before_comparison() {
    let mut invalid = proposal();
    invalid["annotations"][0]["negative"]["outputs"]["new_fee"] = json!("290");
    assert!(run(invalid.clone(), proposal(), CONTEXT, false, 5000, 2).is_null());
    assert!(run(proposal(), invalid, CONTEXT, false, 5000, 2).is_null());
    assert!(run(proposal(), proposal(), "short", false, 5000, 2).is_null());
}

#[test]
fn unresolved_scope_budget_and_solver_error_are_distinct() {
    let mut changed = proposal();
    changed["spec"]["scope"] = json!("Different currency");
    let scope = run(proposal(), changed, CONTEXT, false, 5000, 2);
    assert_eq!(scope["status"], "unresolved");
    let timeout = run(proposal(), narrowed(), CONTEXT, true, 0, 2);
    assert_eq!(timeout["status"], "unresolved");
    let error = run(proposal(), narrowed(), CONTEXT, false, 5000, 3);
    assert_eq!(error["status"], "error");
    assert_eq!(error["annotations"].as_array().unwrap().len(), 2);
}
