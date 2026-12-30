//! Exercise public archive and replay commands with real solver evidence.
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

fn run(command: &mut Command, code: i32) -> Value {
    let output = command.output().unwrap();
    expect(output, code)
}

fn expect(output: Output, code: i32) -> Value {
    assert_eq!(
        output.status.code(),
        Some(code),
        "stdout {} stderr {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["exit_code"], code);
    result
}

struct Fixture {
    root: tempfile::TempDir,
    dir: PathBuf,
    spec: PathBuf,
    model: PathBuf,
    report: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("archive");
        let f = Self {
            spec: root.path().join("spec.json"),
            model: root.path().join("model.json"),
            report: root.path().join("report.json"),
            dir,
            root,
        };
        f.write_spec(1, true);
        f
    }

    fn write_spec(&self, revision: u32, approved: bool) {
        let manifest = json!({
            "version":1,"scope":"Synthetic identity bit for history tests",
            "inputs":[{"name":"flag","type":"bool"}],"outputs":[{"name":"out","type":"bool"}],
            "requirements":[{"id":"BIT-01","revision":revision,"description":"Copy the bit.",
                "required":true,"approved":approved,"assert":{"eq":[{"ref":"out"},{"ref":"flag"}]}}]
        });
        fs::write(&self.spec, manifest.to_string()).unwrap();
    }

    fn verify(&self, invert: bool, cached: bool, budget: u64, code: i32) -> Value {
        let input = json!({"ref":"flag"});
        let expr = if invert { json!({"not":input}) } else { input };
        fs::write(
            &self.model,
            json!({"version":1,"bindings":[{"name":"out","value":expr}]}).to_string(),
        )
        .unwrap();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
        cmd.args([
            "verify",
            "--format",
            "json",
            "--timeout-ms",
            &budget.to_string(),
            "--spec",
        ])
        .arg(&self.spec)
        .arg("--model")
        .arg(&self.model);
        if cached {
            cmd.arg("--cache-dir").arg(self.root.path().join("cache"));
        }
        let out = cmd.output().unwrap();
        fs::write(&self.report, &out.stdout).unwrap();
        expect(out, code)
    }

    fn command(&self, action: &str) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
        cmd.args(["history", action, "--dir"]).arg(&self.dir);
        cmd
    }

    fn archive(&self, revision: &str) -> Command {
        let mut cmd = self.command("archive");
        cmd.args(["--revision", revision, "--spec"])
            .arg(&self.spec)
            .arg("--model")
            .arg(&self.model)
            .arg("--report")
            .arg(&self.report);
        cmd
    }

    fn replay(&self, revisions: &[&str]) -> Command {
        let mut cmd = self.command("replay");
        for r in revisions {
            cmd.args(["--revision", r]);
        }
        cmd
    }

    fn snapshot(&self, id: &str) -> PathBuf {
        self.dir.join(format!("revision-{id}.json"))
    }
}

#[test]
fn ordered_regression_and_fix_survive_deleting_the_originals() {
    let f = Fixture::new();
    for (id, invert) in [("Z", false), ("B", true), ("A", false)] {
        f.verify(invert, false, 5000, i32::from(invert));
        let stored = run(&mut f.archive(id), 0);
        assert_eq!(stored["published"], true);
        assert_eq!(stored["release_authority"], false);
        let bytes = fs::read(f.snapshot(id)).unwrap();
        let saved: Value = serde_json::from_slice(&bytes).unwrap();
        for (k, p) in [
            ("spec", &f.spec),
            ("model", &f.model),
            ("report", &f.report),
        ] {
            assert_eq!(saved[k].as_str().unwrap().as_bytes(), fs::read(p).unwrap());
        }
    }
    for path in [&f.spec, &f.model, &f.report] {
        fs::remove_file(path).unwrap();
    }
    let timeline = run(&mut f.replay(&["Z", "B", "A"]), 0);
    assert_eq!(timeline["release_authority"], false);
    assert_eq!(
        timeline["first_failure"],
        json!({"revision":"B","ids":["BIT-01"]})
    );
    let rows = &timeline["entries"];
    assert_eq!(rows[0]["change"], "baseline");
    assert_eq!(rows[1]["change"], "regression");
    assert_eq!(rows[1]["new_failures"], json!(["BIT-01"]));
    assert_eq!(rows[2]["change"], "fix");
    assert_eq!(rows[2]["resolved"], json!(["BIT-01"]));
    assert!(rows
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["audit"]["queries_replayed"] == 2));
}

#[test]
fn changes_and_gaps_never_count_as_fixes() {
    let f = Fixture::new();
    f.verify(true, false, 5000, 1);
    run(&mut f.archive("bad"), 0);
    f.write_spec(2, true);
    f.verify(false, false, 5000, 0);
    run(&mut f.archive("newRule"), 0);
    f.verify(false, true, 5000, 0);
    let warm = f.verify(false, true, 5000, 0);
    assert_eq!(warm["cache"]["reused"], 1);
    run(&mut f.archive("isolated"), 0);
    f.verify(false, true, 6000, 0);
    run(f.archive("budget").args(["--timeout-ms", "6000"]), 0);
    fs::remove_dir_all(f.root.path().join("cache")).unwrap();
    let mut replay = f.replay(&["bad", "newRule", "isolated", "budget"]);
    for ms in ["5000", "5000", "5000", "6000"] {
        replay.args(["--timeout-ms", ms]);
    }
    let out = run(&mut replay, 0);
    let rows = &out["entries"];
    assert_eq!(rows[1]["change"], "requirements_changed");
    assert_eq!(rows[2]["change"], "settings_changed");
    assert_eq!(rows[3]["change"], "settings_changed");
    assert_eq!(rows[2]["audit"]["queries_replayed"], 2);
    let out = run(&mut f.replay(&["budget"]), 2);
    assert_eq!(out["entries"][0]["change"], "gap");
    f.write_spec(3, false);
    f.verify(false, false, 5000, 2);
    run(&mut f.archive("draft"), 0);
    let out = run(
        &mut f.replay(&["bad", "missing", "newRule", "draft", "isolated"]),
        2,
    );
    let rows = &out["entries"];
    assert_eq!(rows[1]["change"], "gap");
    assert_eq!(rows[2]["change"], "after_gap");
    assert_eq!(rows[3]["change"], "incomplete");
    assert_eq!(rows[4]["change"], "after_gap");
}

#[test]
fn unknown_guard_leaves_a_visible_gap_between_failure_and_pass() {
    let f = Fixture::new();
    f.verify(true, false, 5000, 1);
    run(&mut f.archive("before"), 0);
    let mut spec: Value = serde_json::from_slice(&fs::read(&f.spec).unwrap()).unwrap();
    spec["requirements"][0]["when"] = json!({"bool":false});
    fs::write(&f.spec, spec.to_string()).unwrap();
    let unknown = f.verify(false, false, 5000, 2);
    assert_eq!(unknown["results"][0]["outcome"], "unknown");
    let rejected = run(&mut f.archive("unknown"), 2);
    assert_eq!(rejected["published"], false);
    assert!(!f.snapshot("unknown").exists());
    f.write_spec(1, true);
    f.verify(false, false, 5000, 0);
    run(&mut f.archive("after"), 0);
    let out = run(&mut f.replay(&["before", "unknown", "after"]), 2);
    assert_eq!(out["entries"][1]["change"], "gap");
    assert_eq!(out["entries"][2]["change"], "after_gap");
    assert!(out["entries"][2].get("resolved").is_none());
}

#[test]
fn label_and_budget_arity_are_checked_before_access() {
    let f = Fixture::new();
    let ids: Vec<_> = (0..33).map(|i| format!("id_{i}")).collect();
    let too_many: Vec<_> = ids.iter().map(String::as_str).collect();
    for mut invalid in [f.replay(&too_many), f.replay(&["same", "same"]), {
        let mut mismatch = f.replay(&["a", "b", "c"]);
        mismatch.args(["--timeout-ms", "20", "--timeout-ms", "30"]);
        mismatch
    }] {
        let out = run(&mut invalid, 2);
        assert!(out["diagnostic"].is_string());
        assert!(out.get("entries").is_none());
    }
    assert!(!f.dir.exists());
}

#[test]
fn invalid_reports_and_unresolved_attempts_leave_no_snapshot() {
    let f = Fixture::new();
    f.verify(false, false, 0, 2);
    let refused = run(f.archive("zero").args(["--timeout-ms", "0"]), 2);
    assert_eq!(refused["published"], false);
    let mut bad = f.verify(false, false, 5000, 0);
    bad["version"] = json!(99);
    fs::write(&f.report, bad.to_string()).unwrap();
    run(&mut f.archive("future"), 2);
    fs::write(&f.report, b"{").unwrap();
    run(&mut f.archive("truncated"), 2);
    f.verify(false, false, 5000, 0);
    fs::write(&f.model, b"{}").unwrap();
    run(&mut f.archive("mismatch"), 2);
    assert!(!f.dir.exists());
}

#[test]
fn publication_never_overwrites_and_labels_are_not_paths() {
    let f = Fixture::new();
    f.verify(false, false, 5000, 0);
    for unsafe_name in ["../escape", "a/b", "a\\b", "..", "x.json"] {
        let output = f.archive(unsafe_name).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
    }
    let child = || {
        f.archive("shared")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap()
    };
    let workers = [child(), child()];
    let mut codes = workers.map(|p| p.wait_with_output().unwrap().status.code().unwrap());
    codes.sort();
    assert_eq!(codes, [0, 2]);
    let original = fs::read(f.snapshot("shared")).unwrap();
    f.verify(true, false, 5000, 1);
    run(&mut f.archive("shared"), 2);
    assert_eq!(fs::read(f.snapshot("shared")).unwrap(), original);
    assert_eq!(fs::read_dir(&f.dir).unwrap().count(), 1);
}

#[test]
fn missing_truncated_renamed_or_edited_entries_are_not_evidence() {
    let f = Fixture::new();
    f.verify(false, false, 5000, 0);
    run(&mut f.archive("one"), 0);
    let path = f.snapshot("one");
    let bytes = fs::read(&path).unwrap();
    fs::rename(&path, f.snapshot("two")).unwrap();
    let output = run(f.replay(&["one", "two"]).env("PATH", ""), 2);
    assert_eq!(output["first_failure"], Value::Null);
    fs::rename(f.snapshot("two"), &path).unwrap();
    fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
    run(f.replay(&["one"]).env("PATH", ""), 2);
    let mut edited: Value = serde_json::from_slice(&bytes).unwrap();
    // A harmless report whitespace edit would pass ordinary replay.
    edited["report"] = json!(format!("{} ", edited["report"].as_str().unwrap()));
    fs::write(&path, edited.to_string()).unwrap();
    run(f.replay(&["one"]).env("PATH", ""), 2);
    fs::write(&path, bytes).unwrap();
    run(f.replay(&["one"]).env("PATH", ""), 3);
}

#[cfg(unix)]
#[test]
fn archive_rejects_symlinked_roots_and_leaves() {
    use std::os::unix::fs::symlink;
    let f = Fixture::new();
    f.verify(false, false, 5000, 0);
    run(&mut f.archive("real"), 0);
    symlink(f.snapshot("real"), f.snapshot("alias")).unwrap();
    run(&mut f.replay(&["alias"]), 2);
    let alias = f.root.path().join("alias");
    symlink(&f.dir, &alias).unwrap();
    let mut replay = Command::new(env!("CARGO_BIN_EXE_parallax"));
    replay
        .args(["history", "replay", "--dir"])
        .arg(alias.join(""))
        .args(["--revision", "real"]);
    run(&mut replay, 2);
}
