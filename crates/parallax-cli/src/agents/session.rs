//! Caller-driven JSON requests for an existing agent session. The CLI never
//! spawns another client, writes files, or treats a filename as authentication.

use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::{ensure, Result};
use parallax_agents::{proposal, workflow};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::read;

pub(super) async fn response(
    dir: &Path,
    role: &str,
    prompt: String,
    inputs: &[&[u8]],
) -> Result<Option<Vec<u8>>> {
    ensure!(
        tokio::fs::metadata(dir).await?.is_dir(),
        "expected a session directory"
    );
    let mut digest = Sha256::new().chain_update(b"parallax-session-v1");
    for part in [role.as_bytes(), prompt.as_bytes()]
        .into_iter()
        .chain(inputs.iter().copied())
    {
        digest.update((part.len() as u64).to_be_bytes());
        digest.update(part);
    }
    let name = format!("{role}-{:x}.json", digest.finalize());
    let path = dir.join(&name);
    match tokio::fs::symlink_metadata(&path).await {
        Ok(meta) => {
            ensure!(meta.is_file(), "expected a regular session response");
            Ok(Some(read(&path, 65536).await?))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let task = json!({
                "version":1,"target":"agent_request","provider":"session",
                "status":"awaiting_response","role":role,"prompt":prompt,
                "response_file":name,"release_authority":false,"exit_code":2,
            });
            println!("{}", serde_json::to_string_pretty(&task)?);
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

pub(super) enum Prior {
    Ids(Option<PathBuf>),
    Revision(PathBuf, PathBuf),
}

pub(super) async fn draft(context: &str, dir: &Path, prior: Prior) -> Result<u8> {
    let (previous, previous_context) = match prior {
        Prior::Ids(None) => (None, None),
        Prior::Ids(Some(path)) => (Some(read(&path, 65536).await?), None),
        Prior::Revision(path, text) => {
            let (bytes, text) = tokio::try_join!(read(&path, 65536), read(&text, 16384))?;
            (Some(bytes), Some(text))
        }
    };
    let baseline = match (previous.as_deref(), previous_context.as_deref()) {
        // An ID-only request has no prior context. Never validate its old citations
        // against the current text or pass its old annotations to the author.
        (None, _) => None,
        (Some(bytes), None) => match proposal::decode(bytes) {
            Ok(p) if p.version == 1 && p.spec.version == 1 && !p.spec.requirements.is_empty() => {
                Some(p)
            }
            _ => return super::invalid("expected a previous v1 proposal with requirements"),
        },
        (Some(bytes), Some(text)) => {
            let text = std::str::from_utf8(text)?;
            match proposal::validate(text, bytes) {
                Ok(p) => Some(p),
                Err(e) => return super::invalid(format!("invalid previous proposal: {e:#}")),
            }
        }
    };
    let previous = previous.as_deref().unwrap_or_default();
    let mut ids: Vec<_> = baseline
        .iter()
        .flat_map(|p| &p.spec.requirements)
        .map(|r| r.id.as_str())
        .collect();
    ids.sort_unstable();
    if ids.iter().any(|id| id.trim().is_empty()) || ids.windows(2).any(|pair| pair[0] == pair[1]) {
        return super::invalid("expected distinct nonempty prior IDs");
    }
    let interface = baseline.as_ref().filter(|_| previous_context.is_some());
    let prompt = match workflow::revision_author(context, &ids, interface) {
        Ok(p) => p,
        Err(e) => return super::invalid(e),
    };
    // Append the old context only for revisions. This binds both tasks to the
    // validation inputs without changing existing ID-only response names.
    let mut inputs = vec![context.as_bytes(), previous];
    if let Some(text) = previous_context.as_deref() {
        inputs.push(text);
    }
    let Some(author) = response(dir, "author", prompt, &inputs).await? else {
        return Ok(2);
    };
    let prompt = match workflow::revision_critic(context, &author, &ids, interface) {
        Ok(p) => p,
        Err(e) => return super::invalid(e),
    };
    inputs.push(&author);
    let Some(critic) = response(dir, "critic", prompt, &inputs).await? else {
        return Ok(2);
    };
    let provider = workflow::Provider::Recorded {
        proposal: &author,
        critique: &critic,
    };
    let result = match workflow::draft(context, provider).await {
        Ok(result) => result,
        Err(e) => return super::invalid(e),
    };
    let mut value = serde_json::to_value(result)?;
    value["provider"] = "session".into();
    println!("{}", serde_json::to_string_pretty(&value)?);
    Ok(0)
}
