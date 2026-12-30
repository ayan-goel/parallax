mod events;

use std::{env, path::Path, process::Stdio};

use anyhow::{ensure, Context, Result};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::Command,
};

pub(super) const SCHEMA: &str = r#"{
  "type": "object",
  "properties": {
    "findings": {"type": "array", "items": {"type": "string"}},
    "ambiguities": {"type": "array", "items": {"type": "string"}},
    "boundary_cases": {"type": "array", "items": {"type": "string"}}
  },
  "required": ["findings", "ambiguities", "boundary_cases"],
  "additionalProperties": false
}"#;

fn command(binary: &Path, directory: &Path) -> Command {
    let mut cmd = Command::new(binary);
    // An inherited API key or a remote endpoint could silently switch billing.
    // Let Codex manage its own credentials without reading them into Parallax.
    cmd.env_clear();
    // Keep the host's managed transport and certificate trust. Never inherit
    // API credentials, provider selection or a replacement service URL.
    for name in [
        "PATH",
        "HOME",
        "USER",
        "CODEX_HOME",
        "TMPDIR",
        "SystemRoot",
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "NO_PROXY",
        "http_proxy",
        "https_proxy",
        "no_proxy",
        "SSL_CERT_FILE",
        "CODEX_CA_CERTIFICATE",
        "CODEX_PROXY_CERT",
    ] {
        if let Some(value) = env::var_os(name) {
            cmd.env(name, value);
        }
    }
    cmd.current_dir(directory)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    cmd
}

async fn require_chatgpt(binary: &Path, directory: &Path) -> Result<()> {
    let mut login = command(binary, directory)
        .args(["login", "status"])
        .spawn()
        .context("start codex login status")?;
    let (stdout, stderr) = tokio::try_join!(
        read_response(login.stdout.take().context("login stdout unavailable")?),
        read_response(login.stderr.take().context("login stderr unavailable")?)
    )?;
    // Accept exactly one subscription status across both streams. A second
    // identity or an unrecognized login line must not silently change billing.
    let success = login.wait().await?.success();
    let mut chatgpt = false;
    for stream in [&stdout, &stderr] {
        for line in std::str::from_utf8(stream)
            .context("unrecognized Codex login status")?
            .lines()
            .map(str::trim)
        {
            if line.is_empty() || line.starts_with(events::PATH_WARNING) {
                continue;
            }
            ensure!(
                line == "Logged in using ChatGPT" && !chatgpt,
                "Codex requires an unambiguous ChatGPT login. Check `codex login status`"
            );
            chatgpt = true;
        }
    }
    ensure!(
        success && chatgpt,
        "Codex requires a ChatGPT login. Run `codex login` and sign in with ChatGPT"
    );
    Ok(())
}

pub(super) async fn run(binary: &Path, prompt: &str, schema_text: &str) -> Result<Vec<u8>> {
    let directory = tempfile::tempdir().context("create isolated Codex working directory")?;
    require_chatgpt(binary, directory.path()).await?;

    // Only the schema lives in the temporary working directory. Keep sensitive
    // rule text off the command line, out of the project and out of error reports.
    let schema = directory.path().join("review.schema.json");
    tokio::fs::write(&schema, schema_text).await?;
    let mut cmd = command(binary, directory.path());
    cmd.args([
        "--no-daemon",
        "-a",
        "never",
        "exec",
        // Modern clients have a thread-level preference in addition to
        // feature switches. Do not retry without it on an older client.
        "--no-subagents",
        "--ephemeral",
        "--json",
        "--ignore-user-config",
        "--skip-git-repo-check",
        "--sandbox",
        "read-only",
        "-c",
        "web_search=\"disabled\"",
        "-c",
        "forced_login_method=\"chatgpt\"",
        "-c",
        "project_doc_max_bytes=0",
    ]);
    // The review is text-only. Read-only mode alone still permits file reads
    // and configured external tools, so disable those surfaces explicitly.
    for feature in [
        "shell_tool",
        "unified_exec",
        "apps",
        "plugins",
        "hooks",
        "computer_use",
        "browser_use",
        "view_image",
        "image_generation",
        "memories",
        "multi_agent",
        "multi_agent_v2",
    ] {
        cmd.args(["--disable", feature]);
    }
    let mut child = cmd
        .arg("--output-schema")
        .arg(schema)
        .arg("-")
        .stdin(Stdio::piped())
        .spawn()
        .context("start codex exec")?;
    let mut stdin = child.stdin.take().context("Codex stdin unavailable")?;
    let stdout = child.stdout.take().context("Codex stdout unavailable")?;
    let stderr = child.stderr.take().context("Codex stderr unavailable")?;
    let send = async move {
        stdin.write_all(prompt.as_bytes()).await?;
        stdin.shutdown().await?;
        Ok::<_, anyhow::Error>(())
    };
    let (sent, response, read_only) = tokio::try_join!(
        async { Ok::<_, anyhow::Error>(send.await) },
        events::read(stdout),
        events::read_only(stderr),
    )?;
    let exit = child.wait().await?;
    ensure!(exit.success() || !read_only, "Codex could not write its runtime state. Run with a writable Codex home using the signed-in account");
    ensure!(
        exit.success(),
        "codex exec failed ({exit}). Check ChatGPT login, CLI support for --no-subagents, connectivity and usage limits"
    );
    sent?;
    response.context("Codex exited without a completed message")
}

async fn read_response(stream: impl AsyncRead + Unpin) -> Result<Vec<u8>> {
    // A malformed provider stream must not exhaust memory. Read one extra byte
    // so an oversized message cannot be mistaken for a valid JSON prefix.
    const LIMIT: u64 = 64 * 1024;
    let mut data = Vec::new();
    stream.take(LIMIT + 1).read_to_end(&mut data).await?;
    ensure!(data.len() as u64 <= LIMIT, "Codex response exceeds 64 KiB");
    Ok(data)
}

#[test]
fn preserve_host_transport_without_copying_credentials_or_service_overrides() {
    let cmd = command(Path::new("codex"), Path::new("."));
    let vars: std::collections::BTreeMap<_, _> = cmd.as_std().get_envs().collect();
    for name in [
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "NO_PROXY",
        "http_proxy",
        "https_proxy",
        "no_proxy",
        "SSL_CERT_FILE",
        "CODEX_CA_CERTIFICATE",
        "CODEX_PROXY_CERT",
    ] {
        let key = std::ffi::OsStr::new(name);
        assert!(
            vars.get(key).copied().flatten() == env::var_os(key).as_deref(),
            "transport setting {name} differed"
        );
    }
    for name in [
        "OPENAI_API_KEY",
        "CODEX_API_KEY",
        "OPENAI_BASE_URL",
        "CODEX_THREAD_ID",
    ] {
        assert!(!vars.contains_key(std::ffi::OsStr::new(name)));
    }
}
