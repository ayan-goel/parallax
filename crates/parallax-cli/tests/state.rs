use serde_json::Value;
use std::{path::Path, process::Command};

fn command(mode: &str, model: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/refunds"))
        .args([
            mode,
            "--spec",
            "spec.json",
            "--model",
            model,
            "--system",
            "system.json",
            "--format",
            "json",
        ]);
    cmd
}

#[test]
fn finite_simulation_and_induction_have_different_authority() {
    for (model, expected) in [("correct.json", 0), ("double.json", 1)] {
        let run = command("induct", model).output().unwrap();
        assert_eq!(run.status.code(), Some(expected));
        let checks: Value = serde_json::from_slice(&run.stdout).unwrap();
        assert_eq!(checks["report"]["results"].as_array().unwrap().len(), 9);
        for i in [7, 8] {
            assert_eq!(checks["report"]["results"][i]["outcome"], "proven");
        }

        let run = command("trace", model)
            .env("PATH", "")
            .args(["--history", "history.json"])
            .output()
            .unwrap();
        assert!(run.status.success());
        let trace: Value = serde_json::from_slice(&run.stdout).unwrap();
        assert_eq!(trace["release_authority"], false);
        assert_eq!(trace["required_violations"], expected);
        assert_eq!(trace["steps"][1]["post_invariant"], true);
    }
}
