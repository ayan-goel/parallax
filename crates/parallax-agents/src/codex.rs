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
    for name in ["PATH", "HOME", "USER", "CODEX_HOME", "TMPDIR", "SystemRoot"] {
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
    // Status can be on either stream. Reject unfamiliar formats rather than
    // accepting a successful status from a separately billed API login.
    let chatgpt = [stdout, stderr].iter().any(|stream| {
        String::from_utf8_lossy(stream)
            .lines()
            .any(|line| line.trim() == "Logged in using ChatGPT")
    });
    ensure!(
        login.wait().await?.success() && chatgpt,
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
        "--ephemeral",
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
        .stderr(Stdio::null())
        .spawn()
        .context("start codex exec")?;
    let mut stdin = child.stdin.take().context("Codex stdin unavailable")?;
    let stdout = child.stdout.take().context("Codex stdout unavailable")?;
    let send = async move {
        stdin.write_all(prompt.as_bytes()).await?;
        stdin.shutdown().await?;
        Ok::<_, anyhow::Error>(())
    };
    let (_, response) = tokio::try_join!(send, read_response(stdout))?;
    let exit = child.wait().await?;
    ensure!(
        exit.success(),
        "codex exec failed ({exit}). Check login, CLI version, connectivity and usage limits"
    );
    Ok(response)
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
