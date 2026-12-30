use super::*;
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

const RULE: &str = "Apply 250 bps for enterprise volume above $1 million.";
const VALID: &str = r#"{"findings":[],"ambiguities":["prior volume?"],"boundary_cases":["equal"]}"#;
const LOGIN: &str = "echo 'Logged in using ChatGPT' >&2";

fn events(response: &str) -> String {
    let event = serde_json::json!({"type":"item.completed","item":{"type":"agent_message","text":response}});
    format!("{event}\n{}", serde_json::json!({"type":"turn.completed"}))
}

fn reply(response: &str) -> String {
    format!("cat <<'EVENTS'\n{}\nEVENTS", events(response))
}

struct FakeCodex {
    dir: tempfile::TempDir,
    binary: PathBuf,
}

impl FakeCodex {
    fn new(login: &str, exec: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join("codex");
        // Capture the invocation outside the adapter's disposable workspace so
        // tests can check cleanup and examine exactly what crossed the boundary.
        let script = format!(
            r#"#!/bin/sh
set -eu
if [ "$1" = login ] && [ "$2" = status ]; then
    {login}
    exit 0
fi
pwd > "$0.cwd"
printf '%s\n' "$@" > "$0.args"
while [ "$#" -gt 0 ]; do
    if [ "$1" = --output-schema ]; then
        cp "$2" "$0.schema"
    fi
    shift
done
cat > "$0.input"
{exec}
"#
        );
        fs::write(&binary, script).unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o700)).unwrap();
        Self { dir, binary }
    }

    fn capture(&self, field: &str) -> String {
        fs::read_to_string(self.dir.path().join(format!("codex.{field}"))).unwrap()
    }

    async fn run(&self) -> Result<Review> {
        review_with(&self.binary, RULE, Duration::from_secs(5)).await
    }
}

#[tokio::test]
async fn private_stdin_isolated_workspace_and_draft_only_result() {
    let mock = FakeCodex::new(LOGIN, &reply(VALID));
    let review = serde_json::to_value(mock.run().await.unwrap()).unwrap();
    assert_eq!(review["status"], "draft");
    assert_eq!(review["boundary_cases"][0], "equal");
    assert!(mock.capture("input").contains(RULE));
    let args = mock.capture("args");
    assert!(!args.contains(RULE));
    for option in [
        "--sandbox\nread-only",
        "--ignore-user-config",
        "--ephemeral",
        "--no-subagents",
        "--json",
        "--disable\nmulti_agent",
        "--disable\nmulti_agent_v2",
        "--disable\nmemories",
        "--disable\nshell_tool",
        "web_search=\"disabled\"",
        "forced_login_method=\"chatgpt\"",
    ] {
        assert!(args.contains(option), "missing {option}");
    }
    let schema: serde_json::Value = serde_json::from_str(&mock.capture("schema")).unwrap();
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(schema["required"].as_array().unwrap().len(), 3);
    assert!(!Path::new(mock.capture("cwd").trim()).exists());
}

#[tokio::test]
async fn alternate_or_missing_login_never_starts_exec() {
    for login in [
        "echo 'Logged in using an API key'",
        "echo 'not logged in'; exit 1",
        "echo 'Logged in using ChatGPT'; exit 1",
    ] {
        let mock = FakeCodex::new(login, "exit 7");
        assert!(mock
            .run()
            .await
            .unwrap_err()
            .to_string()
            .contains("ChatGPT"));
        assert!(!mock.binary.with_extension("args").exists());
    }
}

#[tokio::test]
async fn malformed_or_unexpected_results_are_rejected() {
    for response in [
        "not JSON",
        r#"{"findings":[],"ambiguities":[],"boundary_cases":[]}"#,
        r#"{"findings":[" "],"ambiguities":[],"boundary_cases":[]}"#,
        r#"{"findings":[],"ambiguities":[]}"#,
        r#"{"findings":[],"ambiguities":false,"boundary_cases":[]}"#,
        r#"{"findings":[],"ambiguities":[],"boundary_cases":["x"],"approved":true}"#,
    ] {
        let mock = FakeCodex::new(LOGIN, &reply(response));
        assert!(mock.run().await.is_err(), "accepted {response}");
    }
}

#[tokio::test]
async fn malformed_provider_fields_never_leak_into_error_chains() {
    let mock = FakeCodex::new(LOGIN, &reply(&format!("{{\"{RULE}\":false}}")));
    let err = format!("{:#}", mock.run().await.unwrap_err());
    assert!(err.contains("invalid Codex review JSON"));
    assert!(!err.contains(RULE));
}

#[tokio::test]
async fn nonzero_status_invalidates_even_valid_output_and_redacts_stderr() {
    let mock = FakeCodex::new(
        LOGIN,
        &format!("{}\necho '{RULE}' >&2; exit 1", reply(VALID)),
    );
    let err = format!("{:#}", mock.run().await.unwrap_err());
    assert!(err.contains("codex exec failed"));
    assert!(!err.contains(RULE));
}

#[tokio::test]
async fn invalid_input_fails_before_invoking_cli() {
    assert!(review("  ")
        .await
        .unwrap_err()
        .to_string()
        .contains("nonempty"));
    assert!(review(&"x".repeat(16385))
        .await
        .unwrap_err()
        .to_string()
        .contains("16 KiB"));
}

#[tokio::test]
async fn response_limit_stops_stream() {
    let mock = FakeCodex::new(LOGIN, &reply(&"x".repeat(65537)));
    assert!(mock.run().await.unwrap_err().to_string().contains("64 KiB"));
}

#[tokio::test]
async fn hung_review_expires() {
    let mock = FakeCodex::new(LOGIN, "exec sleep 60");
    let err = review_with(&mock.binary, RULE, Duration::from_millis(500))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("timed out"));
}

#[tokio::test]
async fn separate_author_and_critic_sessions_do_not_confer_approval() {
    let context = include_str!("../../../examples/agents/context.txt");
    let proposal = include_str!("../../../examples/agents/draft.json");
    let response = serde_json::json!({"document":proposal});
    let mock = FakeCodex::new(
        LOGIN,
        &format!(
            r#"
if grep -q 'Independently critique' "$0.input"; then
    grep -q 'FEE-02' "$0.input"
    test "$(cat "$0.author")" != "$PWD"
    {}
else
    pwd > "$0.author"
    cat "$0.reply"
fi"#,
            reply(VALID)
        ),
    );
    fs::write(
        mock.binary.with_extension("reply"),
        events(&response.to_string()),
    )
    .unwrap();
    let result = workflow::run(context, workflow::Provider::Codex, &mock.binary)
        .await
        .unwrap();
    assert!(!result.proposal.spec.requirements[0].approved);
    assert_eq!(result.critique.suggestions.boundary_cases, ["equal"]);
}

#[tokio::test]
async fn rejected_author_response_stops_before_second_request() {
    let mock = FakeCodex::new(LOGIN, &reply(r#"{"document":"{}"}"#));
    assert!(
        workflow::run("line", workflow::Provider::Codex, &mock.binary)
            .await
            .is_err()
    );
    assert!(mock.capture("input").contains("Never approve"));
    assert!(!mock.capture("input").contains("Independently critique"));
}

#[tokio::test]
async fn proxy_denial_stops_reconnects_without_echoing_the_message() {
    let mock = FakeCodex::new(
        LOGIN,
        &format!(
            r#"
echo '{{"type":"error","message":"Reconnecting... Proxy connect failed: CONNECT failed status 403 {RULE}"}}'
exec sleep 60"#
        ),
    );
    let error = review_with(&mock.binary, RULE, Duration::from_secs(2))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("403"), "{error}");
    assert!(!format!("{error:#}").contains(RULE));
}

#[tokio::test]
async fn missing_completion_and_failed_turns_cannot_emit_a_review() {
    let valid = events(VALID);
    let message = valid.lines().next().unwrap();
    for stream in [
        message.to_string(),
        format!("{message}\n{{\"type\":\"turn.failed\",\"error\":{{\"message\":\"{RULE}\"}}}}"),
        format!("{valid}\n{valid}"),
        format!("{valid}\n{message}"),
        format!("{valid}\n{RULE}"),
    ] {
        let mock = FakeCodex::new(LOGIN, &format!("cat <<'DATA'\n{stream}\nDATA"));
        let error = mock.run().await.unwrap_err();
        assert!(!format!("{error:#}").contains(RULE));
    }
}

#[tokio::test]
async fn a_second_turn_cannot_reuse_the_first_message() {
    let start = r#"{"type":"turn.started"}"#;
    let valid = events(VALID);
    let message = valid.lines().next().unwrap();
    for stream in [
        format!("{start}\n{valid}\n{start}"),
        format!("{start}\n{message}\n{start}\n{{\"type\":\"turn.completed\"}}"),
        format!("{valid}\n{start}"),
    ] {
        let mock = FakeCodex::new(LOGIN, &format!("cat <<'DATA'\n{stream}\nDATA"));
        assert!(mock.run().await.is_err());
    }
}

#[tokio::test]
async fn transient_event_and_commentary_before_final_message_are_not_the_answer() {
    let mock = FakeCodex::new(
        LOGIN,
        &format!(
            r#"
echo '{{"type":"turn.started"}}'
echo '{{"type":"error","message":"reconnecting"}}'
echo '{{"type":"item.completed","item":{{"type":"agent_message","text":"working"}}}}'
{}"#,
            reply(VALID)
        ),
    );
    assert_eq!(
        mock.run().await.unwrap().suggestions.boundary_cases,
        ["equal"]
    );
}

#[tokio::test]
async fn path_alias_warning_does_not_mask_the_cause_of_failure() {
    let warning = "WARNING: proceeding, even though we could not create PATH aliases: Read-only file system (os error 30)";
    for (cause, expected) in [
        ("unknown option", "codex exec failed"),
        (
            "Error: Read-only file system (os error 30)",
            "runtime state",
        ),
    ] {
        let mock = FakeCodex::new(
            LOGIN,
            &format!("echo '{warning}' >&2\necho '{cause} {RULE}' >&2\nexit 1"),
        );
        let error = mock.run().await.unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
        assert!(!format!("{error:#}").contains(RULE));
    }
}

#[tokio::test]
async fn startup_and_oversized_output_are_bounded_and_redacted() {
    for (script, expected) in [
        ("echo 'Read-only file system' >&2; exit 1", "runtime state"),
        ("head -c 524289 /dev/zero >&2", "diagnostics exceed"),
        ("head -c 524289 /dev/zero", "stream exceeds"),
    ] {
        let mock = FakeCodex::new(LOGIN, script);
        assert!(mock.run().await.unwrap_err().to_string().contains(expected));
    }
}

#[tokio::test]
async fn mixed_login_status_never_starts_a_provider_task() {
    for line in [
        "echo 'Logged in using an API key' >&2",
        "echo 'Logged in using another provider'",
        "echo 'Not logged in'",
        "echo 'Logged in using ChatGPT'",
    ] {
        let mock = FakeCodex::new(&format!("{LOGIN}\n{line}"), &reply(VALID));
        assert!(mock.run().await.is_err(), "{line}");
        assert!(!mock.binary.with_extension("args").exists());
    }
}

#[tokio::test]
async fn tool_events_and_ambiguous_messages_cannot_become_advice() {
    let valid = events(VALID);
    let comment = valid.replace(
        "\"agent_message\"",
        "\"agent_message\",\"phase\":\"commentary\"",
    );
    for stream in [
        format!(
            r#"{{"type":"item.started","item":{{"type":"command_execution","command":"{RULE}"}}}}
{valid}"#
        ),
        format!(
            r#"{{"type":"item.completed","item":{{"type":"mcp_tool_call"}}}}
{valid}"#
        ),
        format!(
            r#"{{"type":"item.updated","item":{{"type":"collab_tool_call"}}}}
{valid}"#
        ),
        format!(
            r#"{{"type":"item.completed","item":{{"type":"web_search"}}}}
{valid}"#
        ),
        format!(
            r#"{{"type":"turn.failed","type":"turn.started"}}
{valid}"#
        ),
        format!("{valid}\n{{\"type\":\"error\",\"message\":\"{RULE}\"}}"),
        format!("{{\"type\":\"thread.started\"}}\n{{\"type\":\"thread.started\"}}\n{valid}"),
        valid.replace("\"agent_message\"", "\"agent_message\",\"phase\":\"other\""),
        comment,
    ] {
        let mock = FakeCodex::new(LOGIN, &format!("cat <<'DATA'\n{stream}\nDATA"));
        let error = mock.run().await.unwrap_err();
        assert!(!format!("{error:#}").contains(RULE));
    }
}

#[tokio::test]
async fn explicit_final_message_after_commentary_is_accepted() {
    let stream = format!(
        "{}\n{}\n{}",
        r#"{"type":"item.completed","item":{"type":"reasoning","text":"internal"}}"#,
        r#"{"type":"item.completed","item":{"type":"agent_message","phase":"commentary","text":"working"}}"#,
        events(VALID).replace(
            "\"agent_message\"",
            "\"agent_message\",\"phase\":\"final_answer\""
        )
    );
    let mock = FakeCodex::new(LOGIN, &format!("cat <<'DATA'\n{stream}\nDATA"));
    assert_eq!(
        mock.run().await.unwrap().suggestions.boundary_cases,
        ["equal"]
    );
}
