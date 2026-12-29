use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn payment() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/graph/payment.json")
}

fn command(path: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.args(["graph", "--graph"]).arg(path);
    cmd
}

fn report(cmd: &mut Command, exit: i32) -> Value {
    let run = cmd.args(["--format", "json"]).output().unwrap();
    assert_eq!(
        run.status.code(),
        Some(exit),
        "{cmd:?} failed with stderr {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let record: Value = serde_json::from_slice(&run.stdout).unwrap();
    assert_eq!(record["target"], "call_graph");
    assert_eq!(record["version"], 1);
    assert_eq!(record["exit_code"], exit);
    record
}

#[test]
fn text_explains_the_payment_dependencies_and_the_final_decision() {
    let run = command(&payment()).output().unwrap();
    assert!(run.status.success(), "{run:?}");
    let text = String::from_utf8(run.stdout).unwrap();
    for expected in [
        "Pass (exit 0)",
        "Call combined",
        "Depends on capped, merchant, reserve",
        "Abstract caller · Pass",
        "PAY-01 · Proven",
        "PAY-02 · Proven",
    ] {
        assert!(text.contains(expected), "{text}");
    }
}

#[test]
fn only_the_abstract_caller_can_use_a_warm_cache() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("store");
    for (fresh, reused) in [(false, 0), (false, 2), (true, 0)] {
        let mut cmd = command(&payment());
        cmd.arg("--cache-dir").arg(&cache);
        if fresh {
            cmd.arg("--fresh");
        }
        let graph = report(&mut cmd, 0);
        let calls = graph["calls"].as_array().unwrap();
        assert_eq!(calls.len(), 4);
        for call in calls {
            for stage in ["callee", "precondition"] {
                assert_eq!(call[stage]["decision"], "pass");
                assert_eq!(call[stage]["version"], 1);
                assert_eq!(
                    call[stage]["results"][0]["queries"]
                        .as_array()
                        .unwrap()
                        .len(),
                    2
                );
            }
        }
        let caller = &graph["abstract_caller"];
        assert_eq!(caller["cache"]["reused"], reused);
        assert_eq!(caller["cache"]["forced_fresh"], fresh);
        assert_eq!(caller["results"].as_array().unwrap().len(), 2);
        for claim in caller["results"].as_array().unwrap() {
            assert_eq!(claim["outcome"], "proven");
        }
    }
}

#[test]
fn refinement_cannot_bypass_a_broken_or_unchecked_prerequisite() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("broken.json");
    let mut graph: Value = serde_json::from_slice(&fs::read(payment()).unwrap()).unwrap();
    let sum = graph["calls"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|call| call["name"] == "combined")
        .unwrap();
    sum["implementation"]["bindings"][0]["value"] = json!({"u64":0});
    fs::write(&path, serde_json::to_vec(&graph).unwrap()).unwrap();

    let broken = report(command(&path).arg("--refine"), 1);
    let timeout = report(
        command(&payment()).args(["--timeout-ms", "0", "--refine"]),
        2,
    );
    for result in [broken, timeout] {
        assert_eq!(result["calls"].as_array().unwrap().len(), 4);
        assert!(result["abstract_caller"].is_null());
        assert!(result["concrete_caller"].is_null());
        for (i, id) in ["PAY-01", "PAY-02"].iter().enumerate() {
            assert_eq!(result["blocked"][i]["id"], *id);
            assert_eq!(result["blocked"][i]["outcome"], "not_run");
        }
    }
}

#[test]
fn invalid_graph_and_missing_file_have_distinct_exit_codes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("graph.json");
    let missing = command(&path).output().unwrap();
    assert_eq!(missing.status.code(), Some(3));
    fs::write(&path, "{}").unwrap();
    let invalid = command(&path).output().unwrap();
    assert_eq!(invalid.status.code(), Some(2));
    assert!(!invalid.stderr.is_empty());
    let no_cache = command(&payment()).arg("--fresh").output().unwrap();
    assert_eq!(no_cache.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&no_cache.stderr).contains("--cache-dir"));
}
