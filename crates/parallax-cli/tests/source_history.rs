//! Exercise mixed archives, source comparisons and explicit compiler opt-in.
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn parallax(name: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fees"))
        .arg(name);
    cmd
}

fn run(cmd: &mut Command, code: i32) -> Value {
    let out = cmd.output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let value: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(value["exit_code"], code);
    value
}

struct History {
    root: tempfile::TempDir,
    dir: PathBuf,
}
impl History {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("archive");
        Self { root, dir }
    }
    fn archive(&self, label: &str, inputs: &[&str], report: &Value) -> Value {
        let file = self.root.path().join("report.json");
        fs::write(&file, report.to_string()).unwrap();
        let mut cmd = parallax("history");
        cmd.arg("archive")
            .arg("--dir")
            .arg(&self.dir)
            .args(["--spec", "spec.json", "--revision", label, "--report"])
            .arg(file)
            .args(inputs);
        let out = cmd.output().unwrap();
        let value: Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
        assert_eq!(out.status.code().unwrap(), value["exit_code"]);
        assert_eq!(value["release_authority"], false);
        value
    }
    fn source(&self, label: &str, base: &str, candidate: &str, code: i32) -> Value {
        let files = ["--base", base, "--candidate", candidate];
        let report = run(
            parallax("compare")
                .args(["--spec", "spec.json", "--format", "json"])
                .args(files),
            code,
        );
        let result = self.archive(label, &files, &report);
        assert_eq!(result["target"], "source_archive");
        assert_eq!(result["published"], true, "{result}");
        assert_eq!(result["audit"]["compiler_agreement"], "passed");
        report
    }
    fn replay(&self, labels: &[&str]) -> Command {
        let mut cmd = parallax("history");
        cmd.arg("replay").arg("--dir").arg(&self.dir);
        for label in labels {
            cmd.args(["--revision", label]);
        }
        cmd
    }
    fn path(&self, label: &str) -> PathBuf {
        self.dir.join(format!("revision-{label}.json"))
    }
}

#[test]
fn compiled_regression_and_fix_require_explicit_replay_and_stable_base() {
    let h = History::new();
    h.source("base", "before.rs", "after.rs", 0);
    let saved: Value = serde_json::from_slice(&fs::read(h.path("base")).unwrap()).unwrap();
    assert_eq!(saved["version"], 2);
    assert_eq!(
        saved["base"],
        include_str!("../../../examples/fees/before.rs")
    );
    assert_eq!(
        saved["candidate"],
        include_str!("../../../examples/fees/after.rs")
    );
    assert!(saved.get("model").is_none());
    h.source("bug", "before.rs", "threshold.rs", 1);
    h.source("fix", "before.rs", "branches.rs", 0);
    let changed = h.root.path().join("updated.rs");
    fs::write(
        &changed,
        concat!(include_str!("../../../examples/fees/before.rs"), "\n"),
    )
    .unwrap();
    h.source("other", changed.to_str().unwrap(), "threshold.rs", 1);
    fs::remove_file(changed).unwrap();
    fs::remove_file(h.root.path().join("report.json")).unwrap();
    let skipped = run(h.replay(&["bug"]).env("PATH", ""), 2);
    assert_eq!(skipped["target"], "model_history");
    assert_eq!(skipped["entries"][0]["change"], "gap");
    assert!(skipped["entries"][0]["diagnostic"]
        .as_str()
        .unwrap()
        .contains("--include-source"));
    let result = run(
        h.replay(&["base", "bug", "fix", "other"])
            .arg("--include-source"),
        0,
    );
    assert_eq!(result["target"], "evidence_history");
    assert_eq!(result["release_authority"], false);
    assert_eq!(
        result["first_failure"],
        json!({"revision":"bug","ids":["FEE-01"]})
    );
    let rows = &result["entries"];
    assert_eq!(rows[1]["audit"]["compiled_replays"], 6);
    assert_eq!(rows[1]["change"], "regression");
    assert_eq!(rows[2]["change"], "fix");
    assert_eq!(rows[2]["resolved"], json!(["FEE-01"]));
    assert_eq!(rows[3]["change"], "baseline_changed");
    assert!(rows[3].get("new_failures").is_none());
    assert!(rows[3]["settings"]["source"]["compiler"]["version"].is_string());
}

#[test]
fn model_and_source_revisions_share_no_clobber_labels_but_are_incomparable() {
    let h = History::new();
    h.source("bug", "before.rs", "threshold.rs", 1);
    let old = fs::read(h.path("bug")).unwrap();
    let model = ["--model", "correct.json"];
    let report = run(
        parallax("verify")
            .args(["--spec", "spec.json", "--format", "json"])
            .args(model),
        0,
    );
    assert_eq!(h.archive("bug", &model, &report)["exit_code"], 2);
    assert_eq!(old, fs::read(h.path("bug")).unwrap());
    assert_eq!(h.archive("model", &model, &report)["exit_code"], 0);
    let result = run(h.replay(&["bug", "model"]).arg("--include-source"), 0);
    let row = &result["entries"][1];
    assert_eq!(row["change"], "target_changed");
    assert!(row.get("resolved").is_none());
    assert!(row["settings"].get("source").is_none());
}

#[test]
fn altered_snapshot_and_forged_compiled_output_are_not_evidence() {
    let h = History::new();
    let mut report = h.source("bug", "before.rs", "threshold.rs", 1);
    report["replays"][0]["observed"][0] = json!("invalid");
    let result = h.archive(
        "forged",
        &["--base", "before.rs", "--candidate", "threshold.rs"],
        &report,
    );
    assert_eq!(result["published"], false);
    assert_eq!(result["exit_code"], 2);
    assert!(!h.path("forged").exists());
    let file = h.path("bug");
    let saved: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    for (field, value) in [
        ("version", json!(1)),
        ("candidate", json!("")),
        ("base", json!("")),
        ("model", json!("")),
        ("extra", json!(false)),
    ] {
        let mut edited = saved.clone();
        edited[field] = value;
        fs::write(&file, edited.to_string()).unwrap();
        let result = run(
            h.replay(&["bug"]).arg("--include-source").env("PATH", ""),
            2,
        );
        assert_eq!(result["entries"][0]["change"], "gap");
        assert!(result["entries"][0].get("audit").is_none(), "{field}");
    }
}

#[test]
fn archive_rejects_a_stray_candidate_in_model_mode_before_io() {
    let history = History::new();
    let out = parallax("history")
        .args(["archive", "--dir"])
        .arg(&history.dir)
        .args([
            "--revision",
            "mixed",
            "--spec",
            "spec.json",
            "--model",
            "correct.json",
            "--report",
            "spec.json",
            "--candidate",
            "after.rs",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(!history.dir.exists());
}
