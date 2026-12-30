//! Count solver launches independently of the reported sharing decisions.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn graph() -> Value {
    let mut graph: Value =
        serde_json::from_str(include_str!("../../../examples/graph/payment.json")).unwrap();
    let mut call = graph["calls"][2].clone();
    call["name"] = json!("second");
    call["arguments"] = json!(["combined"]);
    graph["calls"].as_array_mut().unwrap().push(call);
    graph
}

fn command(dir: &Path, name: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(dir)
        .args([name, "--graph", "graph.json", "--format", "json"]);
    cmd
}

fn run(cmd: &mut Command, code: i32) -> Value {
    let output = cmd.output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(doc["exit_code"], code);
    doc
}

fn compare(dir: &Path, graph: &Value, code: i32) -> Value {
    fs::write(dir.join("graph.json"), graph.to_string()).unwrap();
    let mut shared = command(dir, "graph");
    let mut original = command(dir, "graph");
    for cmd in [&mut shared, &mut original] {
        cmd.args(["--cache-dir", "store", "--refine"]);
    }
    let result = run(shared.arg("--share-callees"), code);
    let fresh = run(original.arg("--fresh"), code);
    assert_eq!(fresh["version"], 1);
    assert!(fresh.get("callee_origins").is_none());
    assert_eq!(result["version"], 2);
    for key in ["decision", "graph_sha256", "contracts_sha256", "blocked"] {
        assert_eq!(result[key], fresh[key]);
    }
    fn same(left: &Value, right: &Value) {
        if left.is_null() || right.is_null() {
            assert_eq!(left, right);
            return;
        }
        for key in [
            "decision",
            "spec_sha256",
            "model_sha256",
            "solver_version",
            "timeout_ms",
        ] {
            assert_eq!(left[key], right[key]);
        }
        let summarize = |r: &Value| {
            r["results"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| {
                    json!([
                        c["id"],
                        c["revision"],
                        c["approved"],
                        c["outcome"],
                        c["witness"].is_object(),
                        c["cache"]["key"]
                    ])
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(summarize(left), summarize(right));
    }
    for side in [&result, &fresh] {
        assert_eq!(side["calls"].as_array().unwrap().len(), 5);
    }
    for i in 0..5 {
        let a = &result["calls"][i];
        let b = &fresh["calls"][i];
        assert_eq!(a["name"], b["name"]);
        same(&a["callee"], &b["callee"]);
        same(&a["precondition"], &b["precondition"]);
    }
    for kind in ["abstract_caller", "concrete_caller"] {
        same(&result[kind], &fresh[kind]);
    }
    result
}

#[test]
fn repeated_helper_still_requires_a_fresh_proof_at_each_site() {
    let tmp = tempfile::tempdir().unwrap();
    let mut graph = graph();
    let safe = compare(tmp.path(), &graph, 0);
    assert_eq!(safe["callee_origins"], json!({"second":"merchant"}));
    graph["calls"][4]["arguments"] = json!(["gross"]);
    let blocked = compare(tmp.path(), &graph, 1);
    assert_eq!(blocked["callee_origins"], safe["callee_origins"]);
    let second = blocked["calls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "second")
        .unwrap();
    assert_eq!(second["callee"]["decision"], "pass");
    assert_eq!(second["precondition"]["decision"], "fail");
    assert_eq!(blocked["blocked"].as_array().unwrap().len(), 2);
}

#[test]
fn failed_and_unapproved_callees_are_never_shared() {
    let tmp = tempfile::tempdir().unwrap();
    let mut broken = graph();
    for i in [2, 4] {
        broken["calls"][i]["implementation"]["bindings"][0]["value"] = json!({"u64":0});
    }
    let failed = compare(tmp.path(), &broken, 1);
    assert_eq!(failed["callee_origins"], json!({}));
    let mut draft = graph();
    for i in [2, 4] {
        draft["calls"][i]["contract"]["approved"] = json!(false);
    }
    assert_eq!(compare(tmp.path(), &draft, 2)["callee_origins"], json!({}));
    let exhausted = run(
        command(tmp.path(), "graph").args(["--share-callees", "--timeout-ms", "0"]),
        2,
    );
    assert_eq!(exhausted["callee_origins"], json!({}));
}

#[test]
fn replay_requires_the_exact_origin_and_copy_even_when_refinement_succeeds() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut graph = graph();
    graph["calls"][0]["contract"]["ensures"] =
        json!({"le":[{"ref":"total"},{"add":[{"ref":"left"},{"ref":"right"}]}]});
    let report = compare(dir, &graph, 0);
    assert_eq!(report["abstract_caller"]["decision"], "fail");
    assert_eq!(report["concrete_caller"]["decision"], "pass");
    let audit = |document: &Value, shared: bool, code: i32| {
        fs::write(dir.join("proof.json"), document.to_string()).unwrap();
        let mut cmd = command(dir, "replay-evidence");
        cmd.args(["--refine", "--report", "proof.json"]);
        if shared {
            cmd.arg("--share-callees");
        }
        run(&mut cmd, code)
    };
    let checked = audit(&report, true, 0);
    assert_eq!(checked["release_authority"], false);
    assert_eq!(checked["stages"].as_array().unwrap().len(), 12);
    audit(&report, false, 2);
    for origins in [
        json!({}),
        json!({"second":"second"}),
        json!({"second":"capped"}),
    ] {
        let mut edited = report.clone();
        edited["callee_origins"] = origins;
        audit(&edited, true, 2);
    }
    // Timing alone is descriptive. A copied proof must still match its origin exactly.
    let mut edited = report.clone();
    edited["calls"][4]["callee"]["results"][0]["queries"][0]["elapsed_ms"] = json!(123456789);
    audit(&edited, true, 2);
}

#[cfg(unix)]
#[test]
fn real_solver_invocations_drop_only_for_repeated_implementation_queries() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("graph.json"), graph().to_string()).unwrap();
    let script = dir.join("z3");
    fs::write(
        &script,
        r#"#!/bin/sh
if [ "$1" != "-version" ]; then echo query >> queries; fi
PATH="$ORIGINAL_PATH" exec z3 "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    for (shared, count) in [(false, 24), (true, 22)] {
        fs::write(dir.join("queries"), "").unwrap();
        let mut cmd = command(dir, "graph");
        cmd.env("PATH", dir)
            .env("ORIGINAL_PATH", std::env::var_os("PATH").unwrap());
        if shared {
            cmd.arg("--share-callees");
        }
        run(&mut cmd, 0);
        assert_eq!(
            fs::read_to_string(dir.join("queries"))
                .unwrap()
                .lines()
                .count(),
            count
        );
    }
}

#[test]
fn forced_fresh_and_shared_execution_are_mutually_exclusive() {
    let tmp = tempfile::tempdir().unwrap();
    let out = command(tmp.path(), "graph")
        .args(["--fresh", "--cache-dir", "store", "--share-callees"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot be used with"));
}
