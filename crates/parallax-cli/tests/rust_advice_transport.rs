//! End-to-end direct mode without a real account or network.
#![cfg(unix)]

use serde_json::Value;
use std::{env, fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

fn run(dir: &Path, provider: &[&str], status: i32) -> Value {
    let mut paths = vec![dir.to_path_buf()];
    paths.extend(env::split_paths(&env::var_os("PATH").unwrap()));
    let result = Command::new(env!("CARGO_BIN_EXE_parallax"))
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fees"))
        .env("PATH", env::join_paths(paths).unwrap())
        .args([
            "advise-rust",
            "--spec",
            "spec.json",
            "--base",
            "before.rs",
            "--candidate",
            "threshold.rs",
            "--id",
            "FEE-01",
        ])
        .args(provider)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(status), "{result:?}");
    let reply: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(reply["exit_code"], status);
    assert_eq!(reply["original"]["decision"], "fail");
    assert_eq!(reply["release_authority"], false);
    reply
}

#[test]
fn direct_request_contains_only_the_selected_inputs_and_checks_the_answer() {
    let workspace = tempfile::tempdir().unwrap();
    let dir = workspace.path();
    let binary = dir.join("codex");
    fs::write(&binary, r#"#!/bin/sh
set -eu
if [ "$1" = login ]; then
  echo 'Logged in using ChatGPT'
  exit 0
fi
cat > "$0.input"
cat <<'EOF_REPLY'
{"type":"item.completed","item":{"type":"agent_message","text":"{\"version\":1,\"threshold_index\":0,\"explanation\":\"Exclude equality.\",\"operator\":\">\"}"}}
{"type":"turn.completed"}
EOF_REPLY
"#).unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o700)).unwrap();
    let reply = run(dir, &["--codex"], 0);
    assert_eq!(reply["provider"], "codex");
    assert_eq!(reply["replacement"]["decision"], "pass");
    assert_eq!(reply["witnesses"][0]["resolved"], true);
    let input = fs::read_to_string(dir.join("codex.input")).unwrap();
    let fields: Value = serde_json::from_str(input.lines().last().unwrap()).unwrap();
    assert_eq!(fields.as_object().unwrap().len(), 5);
    assert_eq!(fields["id"], "FEE-01");
    assert_eq!(
        fields["spec"],
        include_str!("../../../examples/fees/spec.json")
    );
    assert_eq!(
        fields["candidate"],
        include_str!("../../../examples/fees/threshold.rs")
    );
    assert_eq!(fields["thresholds"][0]["operator"], ">=");
    assert_eq!(fields["witness"]["purpose"], "violation");
    assert!(!input.contains("Widen first"));
}

#[test]
fn provider_failure_retains_the_original_and_has_no_fallback() {
    let dir = tempfile::tempdir().unwrap();
    let binary = dir.path().join("codex");
    fs::write(&binary, "#!/bin/sh\necho 'Logged in using an API key'\n").unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o700)).unwrap();
    for provider in [
        &["--codex"][..],
        &["--recorded", "absent.json"],
        &["--session", "absent"],
    ] {
        let result = run(dir.path(), provider, 3);
        assert!(result["replacement"].is_null());
        assert!(result["diagnostic"].is_string());
    }
}
