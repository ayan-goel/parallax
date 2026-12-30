//! Neither a source filename nor a claimed test result is a proof.
use serde_json::Value;
use std::{env, fs, path::PathBuf, process::Command};

#[test]
fn an_unpinned_module_never_reaches_the_parser_or_solver() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    for (path, _) in parallax_rust::modules::FILES {
        let path = d.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"unreviewed").unwrap();
    }
    fs::write(d.join("observations"), "{}").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_parallax"))
        .current_dir(d)
        .env("PATH", "")
        .args([
            "check-module",
            "--root",
            ".",
            "--contract",
            "identity",
            "--observations",
            "observations",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unreviewed module input"));
}

// Keep this inventory independent of the translator. Checking totals alone
// would miss a dropped claim replaced by a repeated successful one.
const PROFILES: &[(&str, &[&str])] = &[
    ("identity", &["ID-01", "ID-02", "ID-03"]),
    (
        "amounts",
        &[
            "TEXT-USD",
            "TEXT-BHD",
            "TEXT-JPY",
            "FLOAT-USD",
            "FLOAT-BHD",
            "FLOAT-JPY",
            "MINOR-USD",
        ],
    ),
    (
        "percentage",
        &[
            "PCT-01", "PCT-02", "PCT-03", "PCT-04", "PCT-05", "PCT-06", "PCT-07", "PCT-08",
            "PCT-09", "PCT-10",
        ],
    ),
    ("percentage-rule", &["RATE-01", "RATE-02", "RATE-03"]),
    ("percentage-json", &["MAP-01", "MAP-02", "MAP-03", "MAP-04"]),
];

fn run(command: &mut Command, code: i32) -> Value {
    let output = command.output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(code),
        "{command:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["release_authority"], false);
    assert_eq!(document["exit_code"], code);
    document
}

#[test]
#[ignore = "requires the reviewed checkout and two independent native records from docs/module-profiles.md"]
fn check_and_audit_published_profiles() {
    let root = env::var_os("HS").expect("set HS to the reviewed checkout");
    let records =
        PathBuf::from(env::var_os("PARALLAX_NATIVE_DIR").expect("set PARALLAX_NATIVE_DIR"));
    let tmp = tempfile::tempdir().unwrap();
    let saved = tmp.path().join("check.json");
    for &(name, ids) in PROFILES {
        let file = if name == "percentage-json" {
            "native-json.json"
        } else {
            "native.json"
        };
        let check = || {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
            cmd.args(["check-module", "--contract", name, "--root"])
                .arg(&root)
                .arg("--observations")
                .arg(records.join(file));
            cmd
        };
        let mut report = run(&mut check(), 0);
        assert_eq!(report["contract"], name);
        assert_eq!(report["observations_match"], true);
        let results = report["verification"]["results"].as_array().unwrap();
        assert_eq!(results.len(), ids.len());
        for (result, &id) in results.iter().zip(ids) {
            assert_eq!(result["id"], id);
            assert_eq!(result["approved"], true);
            assert_eq!(result["required"], true);
            assert_eq!(result["outcome"], "proven");
            let queries = result["queries"].as_array().unwrap();
            assert_eq!(queries.len(), 2);
            assert_eq!(queries[0]["purpose"], "feasibility");
            assert_eq!(queries[0]["status"], "sat");
            assert_eq!(queries[1]["purpose"], "violation");
            assert_eq!(queries[1]["status"], "unsat");
        }
        fs::write(&saved, serde_json::to_vec(&report).unwrap()).unwrap();
        let audit = run(check().arg("--audit").arg(&saved), 0);
        assert_eq!(audit["context_matches"], true);
        assert_eq!(audit["saved_exit_code"], 0);
        assert_eq!(audit["verification"]["queries_replayed"], 2 * ids.len());
        assert_eq!(audit["verification"]["solver_agreement"], "passed");

        // A valid nested proof cannot cover a forged native binding. Empty
        // PATH distinguishes early rejection from an attempted solver call.
        report["observations_sha256"] = Value::from("0".repeat(64));
        fs::write(&saved, serde_json::to_vec(&report).unwrap()).unwrap();
        let rejected = run(check().arg("--audit").arg(&saved).env("PATH", ""), 2);
        assert_eq!(rejected["context_matches"], false);
        assert!(rejected["verification"].is_null());
        let expired = run(check().args(["--timeout-ms", "0"]), 2);
        assert_eq!(expired["verification"]["decision"], "incomplete");
    }
}
