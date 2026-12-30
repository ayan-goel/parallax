//! The split fixture inherits the reviewed contracts and claims of payment.json.
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/assembly")
        .join(name)
}

fn cli(name: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.arg(name);
    cmd
}

fn modules() -> Vec<PathBuf> {
    ["cap.json", "merchant.json", "reserve.json", "sum.json"]
        .into_iter()
        .map(example)
        .collect()
}

fn run(wiring: &Path, files: &[PathBuf], expected: i32) -> Vec<u8> {
    let mut cmd = cli("assemble");
    cmd.arg("--wiring").arg(wiring);
    for file in files {
        cmd.arg("--module").arg(file);
    }
    let out = cmd.env("PATH", "").output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(expected),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    if expected != 0 {
        assert!(out.stdout.is_empty());
    }
    out.stdout
}

fn load(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn store(path: &Path, value: &Value) {
    fs::write(path, serde_json::to_vec(value).unwrap()).unwrap();
}

fn discover(path: &Path) -> Value {
    let output = cli("discover")
        .arg("--before")
        .arg(example("../graph/payment.json"))
        .arg("--after")
        .arg(path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn claims(report: &Value) -> Vec<Value> {
    let mut claims = Vec::new();
    let mut record = |name: &str, stage: &str, node: &Value| {
        for claim in node["results"].as_array().unwrap() {
            claims.push(json!([
                name,
                stage,
                claim["id"],
                claim["revision"],
                claim["approved"],
                claim["outcome"]
            ]));
        }
    };
    for call in report["calls"].as_array().unwrap() {
        for stage in ["callee", "precondition"] {
            record(call["name"].as_str().unwrap(), stage, &call[stage]);
        }
    }
    record("caller", "abstract", &report["abstract_caller"]);
    claims
}

#[test]
fn renamed_and_reordered_files_preserve_every_fresh_claim() {
    let root = tempfile::tempdir().unwrap();
    let mut files = modules();
    let wiring = example("wiring.json");
    let original = run(&wiring, &files, 0);
    let cap = root.path().join("renamed.json");
    fs::copy(&files[0], &cap).unwrap();
    files[0] = cap;
    files.reverse();
    let mut permuted = load(&wiring);
    permuted["calls"].as_array_mut().unwrap().reverse();
    let edited = root.path().join("reordered.json");
    store(&edited, &permuted);
    assert_eq!(original, run(&edited, &files, 0));
    let assembled = root.path().join("candidate.json");
    fs::write(&assembled, original).unwrap();
    let audit = discover(&assembled);
    assert_eq!(
        audit["validated"],
        json!(["capped", "combined", "merchant", "reserve"])
    );
    assert_eq!(audit["after"]["decision"], "pass");
    let before = claims(&audit["before"]);
    assert_eq!(before.len(), 10);
    assert!(before.iter().all(|c| c[4] == true && c[5] == "proven"));
    assert_eq!(before, claims(&audit["after"]));
}

#[test]
fn stale_interface_fails_even_when_the_declared_revision_is_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let mut files = modules();
    let wiring = example("wiring.json");
    let cap = load(&files[0]);
    files[0] = root.path().join("incoming.json");
    for (field, value) in [
        ("scope", json!("edited")),
        ("revision", json!(2)),
        ("id", json!("MOVED")),
        ("approved", json!(false)),
    ] {
        let mut edited = cap.clone();
        edited["contract"][field] = value;
        store(&files[0], &edited);
        run(&wiring, &files, 2);
    }
    let mut faulty = cap;
    faulty["implementation"]["bindings"][0]["value"] = json!({"u64":0});
    store(&files[0], &faulty);
    let path = root.path().join("candidate.json");
    fs::write(&path, run(&wiring, &files, 0)).unwrap();
    let audit = discover(&path);
    assert_eq!(audit["direct_changes"], json!(["capped"]));
    assert_eq!(
        audit["affected"],
        json!(["capped", "combined", "merchant", "reserve"])
    );
    assert_eq!(audit["after"]["decision"], "fail");
    assert_eq!(audit["after"]["blocked"].as_array().unwrap().len(), 2);
}

#[test]
fn reject_ambiguous_unused_unresolved_and_oversized_inputs() {
    let root = tempfile::tempdir().unwrap();
    let mut files = modules();
    let wiring = example("wiring.json");
    run(&wiring, &files[1..], 2);
    run(&wiring, &vec![files[0].clone(); 17], 2);
    files.push(files[0].clone());
    run(&wiring, &files, 2);
    let extra = root.path().join("extra.json");
    let mut unused = load(&files[0]);
    unused["contract"]["id"] = json!("EXTRA");
    files[4] = extra.clone();
    run(&wiring, &files, 3);
    store(&extra, &unused);
    run(&wiring, &files, 2);
    fs::write(&extra, vec![b' '; 1024 * 1024 + 1]).unwrap();
    run(&wiring, &files, 3);
    files.pop();
    let mut config = load(&wiring);
    config["calls"][0]["path"] = json!("never-open.json");
    store(&extra, &config);
    run(&extra, &files, 2);
    let mut config = load(&wiring);
    config["calls"][0]["arguments"][0] = json!("combined");
    store(&extra, &config);
    run(&extra, &files, 2);
}

#[test]
fn identity_matches_the_existing_typed_contract_digest_and_never_reads_wiring() {
    let mut cmd = cli("assemble");
    cmd.args(["--identity", "--module"])
        .arg(example("cap.json"));
    let output = cmd.output().unwrap();
    assert!(output.status.success());
    let id: Value = serde_json::from_slice(&output.stdout).unwrap();
    let config = load(&example("wiring.json"));
    for key in ["id", "revision", "contract_sha256"] {
        assert_eq!(id[key], config["calls"][3][key]);
    }
    assert_eq!(
        cmd.arg("--module")
            .arg("missing.json")
            .output()
            .unwrap()
            .status
            .code(),
        Some(2)
    );
}

#[test]
fn shared_module_references_are_expanded_within_the_graph_limit() {
    let root = tempfile::tempdir().unwrap();
    let mut files = modules();
    let mut wiring = load(&example("wiring.json"));
    let path = root.path().join("caller.json");
    let calls = wiring["calls"].as_array_mut().unwrap();
    for i in 0..12 {
        let mut site = calls[3].clone();
        site["name"] = json!(format!("another_cap_{i}"));
        calls.push(site);
    }
    store(&path, &wiring);
    let graph: Value = serde_json::from_slice(&run(&path, &files, 0)).unwrap();
    assert_eq!(graph["calls"].as_array().unwrap().len(), 16);

    // The compact module fits on its own, but its repeated contract cannot
    // be represented in a v1 graph file under the existing 1 MiB limit.
    let mut cap = load(&files[0]);
    cap["contract"]["scope"] = json!("x".repeat(100_000));
    files[0] = root.path().join("large.json");
    store(&files[0], &cap);
    let output = cli("assemble")
        .args(["--identity", "--module"])
        .arg(&files[0])
        .output()
        .unwrap();
    let id: Value = serde_json::from_slice(&output.stdout).unwrap();
    for site in wiring["calls"].as_array_mut().unwrap().iter_mut().skip(3) {
        site["contract_sha256"] = id["contract_sha256"].clone();
    }
    store(&path, &wiring);
    run(&path, &files, 2);
}
