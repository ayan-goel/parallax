use serde_json::Value;
use std::{path::Path, process::Command};

#[test]
fn caller_proof_reuse_requires_valid_current_prerequisites_and_an_identical_contract() {
    let tmp = tempfile::tempdir().unwrap();
    let run = |contract: &str, callee: &str, code: i32| {
        let result = Command::new(env!("CARGO_BIN_EXE_parallax"))
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/contracts"))
            .args([
                "compose",
                "--contract",
                contract,
                "--callee",
                callee,
                "--caller",
                "caller.json",
                "--format",
                "json",
                "--cache-dir",
            ])
            .arg(tmp.path().join("store"))
            .output()
            .unwrap();
        assert_eq!(
            result.status.code(),
            Some(code),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let report: Value = serde_json::from_slice(&result.stdout).unwrap();
        for stage in ["callee", "precondition"] {
            assert_eq!(report[stage]["version"], 1);
            assert_eq!(
                report[stage]["results"][0]["queries"]
                    .as_array()
                    .unwrap()
                    .len(),
                2
            );
        }
        report
    };
    let first = run("contract.json", "callee.json", 0);
    let safe = run("contract.json", "refactor.json", 0);
    let broken = run("contract.json", "broken.json", 1);
    let changed = run("strict.json", "refactor.json", 0);
    assert_ne!(first["callee_sha256"], safe["callee_sha256"]);
    assert_eq!(
        first["caller_obligation_sha256"],
        safe["caller_obligation_sha256"]
    );
    assert_eq!(first["abstract_caller"]["cache"]["solver_calls"], 2);
    assert_eq!(safe["abstract_caller"]["cache"]["reused"], 1);
    assert_eq!(safe["abstract_caller"]["cache"]["solver_calls"], 0);
    assert!(broken["abstract_caller"].is_null());
    assert_eq!(broken["blocked"][0]["outcome"], "not_run");
    assert_ne!(
        safe["caller_obligation_sha256"],
        changed["caller_obligation_sha256"]
    );
    assert_eq!(changed["abstract_caller"]["cache"]["reused"], 0);
    assert_eq!(changed["abstract_caller"]["cache"]["solver_calls"], 2);
}
