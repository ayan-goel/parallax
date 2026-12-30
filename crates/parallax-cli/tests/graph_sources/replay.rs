use super::*;

fn audit(d: &Path, bytes: &[u8], code: i32, offline: bool) -> Value {
    fs::write(d.join("saved"), bytes).unwrap();
    let mut cmd = complete(d);
    if offline {
        cmd.env("PATH", "");
    }
    let out = cmd.args(["--audit", "saved"]).output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(result["version"], 1);
    assert_eq!(result["target"], "rust_graph_sources_replay");
    assert_eq!(result["exit_code"], code);
    assert_eq!(result["release_authority"], false);
    result
}

#[test]
fn reproduce_the_complete_check_without_promoting_either_kind_of_failure() {
    let dir = fixture();
    let d = dir.path();
    for code in [0, 2, 1] {
        match code {
            2 => fs::write(
                d.join("caller"),
                CALLER.replace("merchant, reserve", "reserve, merchant"),
            )
            .unwrap(),
            1 => fs::write(d.join("cap"), CAP.replace("{ 10_000 }", "{ 9_999 }")).unwrap(),
            _ => (),
        }
        let report = run(&mut complete(d), code);
        let result = audit(d, &serde_json::to_vec(&report).unwrap(), 0, false);
        assert_eq!(result["saved_exit_code"], code);
        assert_eq!(result["graph_audit"]["stages"].as_array().unwrap().len(), 9);
        assert_eq!(result["helper_audits"].as_object().unwrap().len(), 4);
        assert_eq!(
            result["helper_audits"]["CAP"]["compiled_replays"],
            if code == 1 { 3 } else { 2 }
        );
    }
}

#[test]
fn check_identity_and_coverage_before_tool_use() {
    let dir = fixture();
    let d = dir.path();
    let report = run(&mut complete(d), 0);
    for (pointer, replacement) in [
        ("/version", json!(2)),
        ("/release_authority", json!(true)),
        ("/caller_executed", json!(true)),
        ("/exit_code", json!(1)),
        ("/timeout_ms", json!(55)),
        ("/caller/returned", json!("other")),
        ("/helpers/CAP/sites", json!(["capped", "sum"])),
        ("/helpers/SUM/check/site", json!("capped")),
        ("/helpers/RESERVE/check/source_sha256", json!("altered")),
        ("/conflicts", json!(["SUM"])),
        ("/graph/abstract_caller/version", json!(2)),
        ("/graph/graph_sha256", json!("other")),
    ] {
        let mut altered = report.clone();
        let target = altered.pointer_mut(pointer).unwrap();
        assert_ne!(*target, replacement);
        *target = replacement;
        let result = audit(d, &serde_json::to_vec(&altered).unwrap(), 2, true);
        assert!(result["graph_audit"].is_null(), "{pointer}");
    }
    let mut missing = report.clone();
    missing["helpers"].as_object_mut().unwrap().remove("SUM");
    for document in [
        missing.to_string(),
        "[]".into(),
        report.to_string().replacen('{', "{\"version\":1,", 1),
    ] {
        audit(d, document.as_bytes(), 2, true);
    }
    let bytes = serde_json::to_vec(&report).unwrap();
    audit(d, &bytes, 3, true);
    fs::write(d.join("cap"), format!("{CAP}\n")).unwrap();
    audit(d, &bytes, 2, true);
    fs::write(d.join("cap"), CAP).unwrap();
    fs::write(d.join("caller"), format!("{CALLER}\n")).unwrap();
    audit(d, &bytes, 2, true);
}

#[test]
fn an_authentic_nested_result_cannot_cover_another_stage() {
    let dir = fixture();
    let d = dir.path();
    let mut report = run(&mut complete(d), 0);
    let data = report["graph"]["calls"][0]["precondition"].clone();
    report["graph"]["calls"][0]["precondition"] = report["graph"]["calls"][0]["callee"].clone();
    let result = audit(d, &serde_json::to_vec(&report).unwrap(), 2, false);
    assert_eq!(result["graph_audit"]["exit_code"], 2);
    assert_eq!(result["helper_audits"], json!({}));
    report["graph"]["calls"][0]["precondition"] = data;
    report["helpers"]["MERCHANT"]["check"]["observations"][0]["compiled"] = json!("forged");
    let result = audit(d, &serde_json::to_vec(&report).unwrap(), 2, false);
    assert_eq!(result["graph_audit"]["exit_code"], 0);
    assert_eq!(result["helper_audits"]["MERCHANT"]["exit_code"], 2);
}
