//! Read the CLI's newline-delimited JSON without copying provider diagnostics
//! into errors. Codex can report a denied tunnel and then retry for minutes.
use anyhow::{bail, ensure, Result};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, BufReader};

const STREAM_LIMIT: usize = 512 * 1024;
const RESPONSE_LIMIT: usize = 64 * 1024;

pub(super) async fn read(stream: impl AsyncRead + Unpin) -> Result<Option<Vec<u8>>> {
    // Bound total framing, intermediate items, and even unterminated lines.
    let mut reader = BufReader::new(stream.take((STREAM_LIMIT + 1) as u64));
    let mut line = Vec::new();
    let mut total = 0;
    let mut last = None;
    let mut started = false;
    let mut completed = false;
    loop {
        line.clear();
        let size = reader.read_until(b'\n', &mut line).await?;
        if size == 0 {
            break;
        }
        total += size;
        ensure!(total <= STREAM_LIMIT, "Codex event stream exceeds 512 KiB");
        let event: Value = serde_json::from_slice(&line)
            .map_err(|_| anyhow::anyhow!("invalid Codex event JSON"))?;
        let kind = event["type"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("missing Codex event type"))?;
        match kind {
            "turn.started" => {
                // Some streams omit the initial marker. A start after an
                // agent message still belongs to a different turn.
                ensure!(!started && last.is_none(), "unexpected second Codex turn");
                started = true;
            }
            "error" | "turn.failed" => {
                let message = event["message"]
                    .as_str()
                    .or_else(|| event["error"]["message"].as_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                if message.contains("403")
                    && (message.contains("proxy") || message.contains("connect failed"))
                {
                    bail!("Codex proxy denied the connection (HTTP 403). Check that the cloud network permits chatgpt.com");
                }
                if kind == "turn.failed" {
                    bail!("Codex turn failed. Check ChatGPT login, connectivity and subscription limits");
                }
            }
            "item.completed" if event["item"]["type"] == "agent_message" => {
                ensure!(!completed, "unexpected Codex message after completion");
                let text = event["item"]["text"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("missing Codex message text"))?;
                ensure!(
                    text.len() <= RESPONSE_LIMIT,
                    "Codex response exceeds 64 KiB"
                );
                last = Some(text.as_bytes().to_vec());
            }
            "turn.completed" => {
                ensure!(!completed && last.is_some(), "unexpected Codex completion");
                completed = true;
            }
            _ => {}
        }
    }
    Ok(if completed { last } else { None })
}

/// Detect startup errors before the CLI begins emitting JSON. Avoid exposing
/// arbitrary stderr, which can contain user data or authentication details.
pub(super) async fn read_only(stream: impl AsyncRead + Unpin) -> Result<bool> {
    let mut bytes = Vec::new();
    stream
        .take((STREAM_LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .await?;
    ensure!(
        bytes.len() <= STREAM_LIMIT,
        "Codex diagnostics exceed 512 KiB"
    );
    // Codex also emits this nonfatal warning on successful --help runs.
    // A separate error on a later line can still indicate a read-only home.
    const PATH_WARNING: &str = "WARNING: proceeding, even though we could not create PATH aliases:";
    Ok(String::from_utf8_lossy(&bytes).lines().any(|line| {
        !line.trim_start().starts_with(PATH_WARNING) && line.contains("Read-only file system")
    }))
}
