//! Matching a physical function name does not establish that the Rust body
//! actually implements the model selected by a graph site.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

const GRAPH: &str = include_str!("../../../examples/graph/payment.json");
const CAP: &str = include_str!("../../../examples/graph/helpers/cap.rs");
const MERCHANT: &str = include_str!("../../../examples/graph/helpers/merchant.rs");

fn command(d: &Path, graph: &str, site: &str, source: &str) -> Command {
    fs::write(d.join("graph"), graph).unwrap();
    fs::write(d.join("helper.rs"), source).unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(d).args([
        "check-helper",
        "--graph",
        "graph",
        "--site",
        site,
        "--source",
        "helper.rs",
    ]);
    cmd
}

fn run(cmd: &mut Command, exit: i32) -> Value {
    let out = cmd.output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(exit),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(report["version"], 1);
    assert_eq!(report["target"], "rust_helper");
    assert_eq!(report["release_authority"], false);
    assert_eq!(report["exit_code"], exit);
    report
}

#[test]
fn verify_the_named_helper_against_both_contract_and_reference_body() {
    let dir = tempfile::tempdir().unwrap();
    for (site, name, source) in [("capped", "CAP", CAP), ("merchant", "MERCHANT", MERCHANT)] {
        let report = run(&mut command(dir.path(), GRAPH, site, source), 0);
        assert_eq!(report["contract"], name);
        assert_eq!(report["site"], site);
        assert_eq!(report["report"]["decision"], "incomplete");
        let results = &report["report"]["results"];
        assert_eq!(results[0]["id"], name);
        assert_eq!(results[0]["outcome"], "proven");
        assert_eq!(results[1]["id"], "__pg_correspondence");
        assert_eq!(results[1]["approved"], false);
        assert_eq!(results[1]["outcome"], "proven");
        assert_eq!(report["observations"].as_array().unwrap().len(), 2);
        assert!(report["compiler"]["harness_sha256"].is_string());
    }
}

#[test]
fn one_cent_cap_error_and_broken_reference_are_distinct() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let wrong = CAP.replace("{ 10_000 }", "{ 9_999 }");
    let report = run(&mut command(d, GRAPH, "capped", &wrong), 1);
    assert_eq!(report["report"]["results"][0]["outcome"], "proven");
    assert_eq!(report["report"]["results"][1]["outcome"], "refuted");
    let witness = &report["observations"][2];
    assert_eq!(witness["purpose"], "violation");
    assert_eq!(witness["modeled"], "10000");
    assert_eq!(witness["compiled"], "9999");
    assert_eq!(witness["interpreted"], witness["compiled"]);
    let mut graph: Value = serde_json::from_str(GRAPH).unwrap();
    graph["calls"][3]["implementation"]["bindings"][0]["value"] = json!({"u64":0});
    let body = "pub fn CAP(amount:u64)->u64 { 0 }";
    let both_wrong = run(&mut command(d, &graph.to_string(), "capped", body), 1);
    assert_eq!(both_wrong["report"]["results"][0]["outcome"], "refuted");
    assert_eq!(both_wrong["report"]["results"][1]["outcome"], "proven");
}

#[test]
fn equality_only_applies_inside_the_original_precondition() {
    let d = tempfile::tempdir().unwrap();
    let guarded = MERCHANT
        .replace("    ((", "    if pool > 10_000 { 0 } else { ((")
        .replace("as u64", "as u64 }");
    let limited = run(&mut command(d.path(), GRAPH, "merchant", &guarded), 0);
    let rows = &limited["report"]["results"];
    assert_eq!(rows[0]["when"], rows[1]["when"]);
    let mut graph: Value = serde_json::from_str(GRAPH).unwrap();
    graph["calls"][2]["contract"]["requires"] = json!({"bool":true});
    let expanded = run(
        &mut command(d.path(), &graph.to_string(), "merchant", &guarded),
        1,
    );
    assert_eq!(expanded["report"]["results"][1]["outcome"], "refuted");
}

#[test]
fn reject_unsupported_body_or_unknown_helper_before_solver_and_compiler() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    for (site, source) in [
        ("absent", CAP),
        ("capped", MERCHANT),
        ("capped", "pub fn CAP(amount:u64)->u64 { amount + 1 }"),
        ("capped", "pub fn WRONG(amount:u64)->u64 { amount }"),
        (
            "capped",
            "pub fn CAP(amount:u64)->u64 { unsafe { amount } }",
        ),
        ("capped", include_str!("../../../examples/graph/caller.rs")),
    ] {
        let doc = run(command(d, GRAPH, site, source).env("PATH", ""), 2);
        assert!(doc["diagnostic"].is_string());
        assert!(doc["compiler"].is_null() && doc["report"].is_null());
    }
    let mut graph: Value = serde_json::from_str(GRAPH).unwrap();
    graph["calls"][3]["contract"]["approved"] = json!(false);
    let draft = run(&mut command(d, &graph.to_string(), "capped", CAP), 2);
    assert_eq!(draft["report"]["results"][0]["approved"], false);
    assert!(draft["compiler"].is_object());
    let stopped = run(
        command(d, GRAPH, "capped", CAP).args(["--timeout-ms", "0"]),
        2,
    );
    assert!(stopped["compiler"].is_null());
    let missing = run(command(d, GRAPH, "capped", CAP).env("PATH", ""), 3);
    assert!(missing["compiler"].is_null());
}

#[test]
fn preserve_undefined_reference_and_reject_capture_or_conflicting_implementations() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let mut graph: Value = serde_json::from_str(GRAPH).unwrap();
    graph["calls"][3]["implementation"]["bindings"][0]["value"] =
        json!({"div":[{"ref":"amount"},0]});
    let undefined = run(&mut command(d, &graph.to_string(), "capped", CAP), 1);
    assert!(undefined["observations"]
        .as_array()
        .unwrap()
        .iter()
        .all(|p| p["modeled"].is_null() && p["compiled"] == p["interpreted"]));
    let mut invalid: Value = serde_json::from_str(GRAPH).unwrap();
    invalid["calls"][3]["contract"]["ensures"] = json!({"defined":{"ref":"__pg_source"}});
    let result = run(
        command(d, &invalid.to_string(), "capped", CAP).env("PATH", ""),
        2,
    );
    assert!(result["report"].is_null());
    let mut invalid: Value = serde_json::from_str(GRAPH).unwrap();
    let mut other = graph["calls"][3].clone();
    other["name"] = json!("alternate");
    invalid["calls"].as_array_mut().unwrap().push(other);
    let result = run(
        command(d, &invalid.to_string(), "capped", CAP).env("PATH", ""),
        2,
    );
    assert!(result["diagnostic"]
        .as_str()
        .unwrap()
        .contains("inconsistent definitions"));
}

#[cfg(unix)]
#[test]
fn missing_compiler_preserves_model_evidence_but_blocks_correspondence() {
    use std::{env, os::unix::fs::symlink};
    let dir = tempfile::tempdir().unwrap();
    let solver = env::split_paths(&env::var_os("PATH").unwrap())
        .map(|p| p.join("z3"))
        .find(|p| p.is_file())
        .unwrap();
    symlink(solver.canonicalize().unwrap(), dir.path().join("z3")).unwrap();
    let report = run(
        command(dir.path(), GRAPH, "capped", CAP).env("PATH", dir.path()),
        3,
    );
    assert_eq!(report["report"]["results"][1]["outcome"], "proven");
    assert!(report["compiler"].is_null());
    assert_eq!(report["observations"], json!([]));
}

fn audit(d: &Path, graph: &str, site: &str, source: &str, saved: &Value, code: i32) -> Value {
    fs::write(d.join("saved.json"), saved.to_string()).unwrap();
    let out = command(d, graph, site, source)
        .args(["--audit", "saved.json"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(result["target"], "rust_helper_replay");
    assert_eq!(result["version"], 1);
    assert_eq!(result["exit_code"], code);
    assert_eq!(result["release_authority"], false);
    result
}

#[test]
fn audit_preserves_reproduced_failures_and_incomplete_approval() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let mut graph: Value = serde_json::from_str(GRAPH).unwrap();
    graph["calls"][3]["contract"]["approved"] = json!(false);
    let draft = graph.to_string();
    let wrong = CAP.replace("{ 10_000 }", "{ 9_999 }");
    for (graph, source, exit, observations) in [
        (GRAPH, CAP, 0, 2),
        (GRAPH, &wrong, 1, 3),
        (&draft, CAP, 2, 2),
    ] {
        let saved = run(&mut command(d, graph, "capped", source), exit);
        let result = audit(d, graph, "capped", source, &saved, 0);
        assert_eq!(result["saved_exit_code"], exit);
        assert_eq!(result["compiled_replays"], observations);
        assert_eq!(result["model_audit"]["queries_replayed"], 4);
        assert_eq!(result["compiler_agreement"], "passed");
    }
}

#[test]
fn require_exact_graph_site_source_compiler_and_each_concrete_value() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let saved = run(&mut command(d, GRAPH, "capped", CAP), 0);
    for (path, value) in [
        ("/contract", json!("OTHER")),
        ("/site", json!("other")),
        ("/exit_code", json!(1)),
        ("/contract_sha256", json!("changed")),
        ("/frontend_version", json!("other")),
        ("/compiler/flags", json!([])),
        ("/compiler/harness_sha256", json!("changed")),
        ("/report/results/1/approved", json!(true)),
        ("/observations/0/inputs/amount", json!("not an integer")),
        ("/observations/0/compiled", json!("fake")),
        ("/observations/0/modeled", json!("changed")),
        ("/observations", json!([])),
    ] {
        let mut altered = saved.clone();
        let field = altered.pointer_mut(path).unwrap();
        assert_ne!(field, &value);
        *field = value;
        let result = audit(d, GRAPH, "capped", CAP, &altered, 2);
        assert!(result["diagnostic"].is_string());
    }
    for (graph, site, source) in [
        (format!("{GRAPH} "), "capped", CAP.to_owned()),
        (GRAPH.to_owned(), "merchant", CAP.to_owned()),
        (GRAPH.to_owned(), "capped", format!("{CAP}\n")),
    ] {
        let rejected = audit(d, &graph, site, &source, &saved, 2);
        assert!(rejected["model_audit"].is_null());
    }
    let wrong = run(
        command(d, GRAPH, "capped", CAP).args(["--timeout-ms", "0"]),
        2,
    );
    audit(d, GRAPH, "capped", CAP, &wrong, 2);
    let malformed = audit(d, GRAPH, "capped", CAP, &json!([]), 2);
    assert!(malformed["model_audit"].is_null());
}

#[test]
fn audit_never_accepts_a_different_budget_or_a_missing_tool() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let saved = run(&mut command(d, GRAPH, "capped", CAP), 0);
    let path = d.join("check.json");
    fs::write(&path, saved.to_string()).unwrap();
    for (flags, exit) in [(&["--timeout-ms", "1000"][..], 2), (&[][..], 3)] {
        let out = command(d, GRAPH, "capped", CAP)
            .arg("--audit")
            .arg(&path)
            .args(flags)
            .env("PATH", "")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(exit));
        let result: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(result["model_audit"]["queries_replayed"], 0);
        assert_eq!(result["compiled_replays"], 0);
    }
    fs::write(&path, saved.to_string().replacen('{', "{\"version\":1,", 1)).unwrap();
    let duplicate = command(d, GRAPH, "capped", CAP)
        .arg("--audit")
        .arg(&path)
        .env("PATH", "")
        .output()
        .unwrap();
    assert_eq!(duplicate.status.code(), Some(2));
    let doc: Value = serde_json::from_slice(&duplicate.stdout).unwrap();
    assert!(doc["model_audit"].is_null());
}

#[test]
fn replay_binds_the_method_grammar_and_keeps_existing_reports_compatible() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    for (site, source, tag, other) in [
        ("capped", CAP, "0.1.0+chains.1", "0.1.0+methods.1"),
        (
            "reserve",
            include_str!("../../../examples/graph/helpers/reserve.rs"),
            "0.1.0+methods.1",
            "0.1.0+chains.1",
        ),
        (
            "combined",
            include_str!("../../../examples/graph/helpers/sum.rs"),
            "0.1.0+methods.1",
            "0.1.0+chains.1",
        ),
    ] {
        let mut saved = run(&mut command(d, GRAPH, site, source), 0);
        assert_eq!(saved["frontend_version"], tag);
        assert_eq!(saved["report"]["results"][1]["outcome"], "proven");
        let replay = audit(d, GRAPH, site, source, &saved, 0);
        assert_eq!(replay["compiled_replays"], 2);
        saved["frontend_version"] = json!(other);
        let rejected = audit(d, GRAPH, site, source, &saved, 2);
        assert!(rejected["model_audit"].is_null());
    }
}

#[test]
fn wrong_divisor_and_repeated_operand_both_produce_compiled_discrepancies() {
    let dir = tempfile::tempdir().unwrap();
    for (site, source) in [
        (
            "reserve",
            "pub fn RESERVE(base:u64)->u64 { base.div_ceil(3) }",
        ),
        (
            "combined",
            "pub fn SUM(left:u64,_right:u64)->u64 { left.saturating_add(left) }",
        ),
    ] {
        let saved = run(&mut command(dir.path(), GRAPH, site, source), 1);
        let violation = &saved["observations"][2];
        assert_eq!(violation["purpose"], "violation");
        assert_eq!(violation["compiled"], violation["interpreted"]);
        assert_ne!(violation["compiled"], violation["modeled"]);
        let result = audit(dir.path(), GRAPH, site, source, &saved, 0);
        assert_eq!(result["saved_exit_code"], 1);
    }
}
