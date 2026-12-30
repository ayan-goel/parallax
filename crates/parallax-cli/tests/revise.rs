//! Session revisions must preserve the original observation boundary before critique.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

const DRAFT: &str = include_str!("../../../examples/agents/draft.json");
const CONTEXT: &str = include_str!("../../../examples/agents/context.txt");
const CRITIQUE: &str = include_str!("../../../examples/agents/critic.json");

fn invoke(dir: &Path, args: &[&str], exit: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_parallax"))
        .current_dir(dir)
        .env("PATH", "")
        .args(["draft", "--context", "new.txt"])
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(exit), "{output:?}");
    if output.stdout.is_empty() {
        assert!(!String::from_utf8_lossy(&output.stderr).contains("PRIVATE"));
        return Value::Null;
    }
    let doc: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(doc["release_authority"], false);
    doc
}

fn revise(dir: &Path, code: i32) -> Value {
    invoke(
        dir,
        &[
            "--session",
            ".",
            "--revise",
            "old.json",
            "--previous-context",
            "old.txt",
        ],
        code,
    )
}

fn setup() -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::write(
        dir.join("old.json"),
        DRAFT.replace("Prior settlements", "PRIVATE assumptions"),
    )
    .unwrap();
    fs::write(
        dir.join("old.txt"),
        format!("{CONTEXT}PRIVATE earlier context\n"),
    )
    .unwrap();
    fs::write(dir.join("new.txt"), CONTEXT).unwrap();
    temp
}

#[test]
fn revision_preserves_the_original_interface_and_isolates_both_tasks() {
    let temp = setup();
    let dir = temp.path();
    let author = revise(dir, 2);
    assert_eq!(author["role"], "author");
    let prompt = author["prompt"].as_str().unwrap();
    assert!(prompt.contains("old_fee") && prompt.contains("new_fee"));
    assert!(prompt.contains("Synthetic USD fee change for one payment"));
    assert!(!prompt.contains("PRIVATE"));
    let plain = ["--session", ".", "--retain-ids", "old.json"];
    let unbound = invoke(dir, &plain, 2);
    assert_ne!(author["response_file"], unbound["response_file"]);
    for request in [&unbound, &author] {
        fs::write(dir.join(request["response_file"].as_str().unwrap()), DRAFT).unwrap();
    }
    let critic = revise(dir, 2);
    assert_eq!(critic["role"], "critic");
    assert!(!critic["prompt"].as_str().unwrap().contains("PRIVATE"));
    assert_ne!(
        critic["response_file"],
        invoke(dir, &plain, 2)["response_file"]
    );
    fs::write(
        dir.join(critic["response_file"].as_str().unwrap()),
        CRITIQUE,
    )
    .unwrap();
    let result = revise(dir, 0);
    assert_eq!(result["status"], "draft");
    assert_eq!(result["critique"]["status"], "draft");
    assert_eq!(
        result["proposal"]["spec"]["requirements"][0]["approved"],
        false
    );
    fs::write(dir.join("old.txt"), CONTEXT).unwrap();
    let next = revise(dir, 2);
    assert_ne!(next["response_file"], author["response_file"]);
    fs::write(dir.join(next["response_file"].as_str().unwrap()), DRAFT).unwrap();
    assert_ne!(revise(dir, 2)["response_file"], critic["response_file"]);
}

#[test]
fn refuses_a_changed_scope_or_field_order_before_requesting_a_critic() {
    let temp = setup();
    let dir = temp.path();
    let author = revise(dir, 2);
    let path = dir.join(author["response_file"].as_str().unwrap());
    let original: Value = serde_json::from_str(DRAFT).unwrap();
    for field in ["scope", "inputs", "outputs", "id"] {
        let mut changed = original.clone();
        match field {
            "scope" => changed["spec"]["scope"] = json!("PRIVATE changed units"),
            "id" => {
                changed["spec"]["requirements"][1]["id"] = json!("OTHER");
                changed["annotations"][1]["id"] = json!("OTHER");
            }
            _ => changed["spec"][field].as_array_mut().unwrap().reverse(),
        }
        fs::write(&path, serde_json::to_vec(&changed).unwrap()).unwrap();
        assert!(revise(dir, 2).is_null(), "{field}");
    }
    fs::write(&path, DRAFT.replace("new_fee", "candidate_fee")).unwrap();
    assert!(revise(dir, 2).is_null());
    fs::write(&path, DRAFT.replace("Preserve the prior", "Keep the prior")).unwrap();
    assert_eq!(revise(dir, 2)["role"], "critic");
}

#[test]
fn requires_both_prior_files_and_a_session_and_validates_old_citations() {
    let temp = setup();
    let dir = temp.path();
    fs::write(dir.join("old.txt"), "PRIVATE too short").unwrap();
    assert!(revise(dir, 2).is_null());
    // Context decoding keeps the file error convention of the original draft command.
    fs::write(dir.join("old.txt"), [0xff]).unwrap();
    assert!(revise(dir, 3).is_null());
    fs::write(dir.join("old.txt"), CONTEXT).unwrap();
    fs::write(dir.join("new.txt"), [0xff]).unwrap();
    assert!(revise(dir, 3).is_null());
    fs::write(dir.join("new.txt"), CONTEXT).unwrap();
    for extra in [
        &["--session", ".", "--revise", "old.json"][..],
        &["--session", ".", "--previous-context", "old.txt"],
        &[
            "--codex",
            "--revise",
            "old.json",
            "--previous-context",
            "old.txt",
        ],
        &[
            "--recorded",
            "old.json",
            "--critique",
            "x",
            "--revise",
            "old.json",
            "--previous-context",
            "old.txt",
        ],
        &[
            "--session",
            ".",
            "--revise",
            "old.json",
            "--previous-context",
            "old.txt",
            "--retain-ids",
            "old.json",
        ],
    ] {
        assert!(invoke(dir, extra, 2).is_null());
    }
}
