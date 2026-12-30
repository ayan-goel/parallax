//! Caller-driven JSON requests for an existing agent session. The CLI never
//! spawns another client, writes files, or treats a filename as authentication.

use std::{io::ErrorKind, path::Path};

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

pub(super) async fn draft(context: &str, dir: &Path, retain: Option<&Path>) -> Result<u8> {
    // A previous proposal supplies ID names only. Its old citations refer to
    // its own context, so do not validate them against the new document.
    let previous = if let Some(path) = retain {
        read(path, 65536).await?
    } else {
        Vec::new()
    };
    let baseline = if retain.is_some() {
        match serde_json::from_slice::<proposal::Proposal>(&previous) {
            Ok(p) if p.version == 1 && p.spec.version == 1 && !p.spec.requirements.is_empty() => {
                Some(p)
            }
            _ => return super::invalid("expected a previous v1 proposal with requirements"),
        }
    } else {
        None
    };
    let mut ids: Vec<_> = baseline
        .iter()
        .flat_map(|p| &p.spec.requirements)
        .map(|r| r.id.as_str())
        .collect();
    ids.sort_unstable();
    if ids.iter().any(|id| id.trim().is_empty()) || ids.windows(2).any(|pair| pair[0] == pair[1]) {
        return super::invalid("expected distinct nonempty prior IDs");
    }
    let prompt = match workflow::session_author(context, &ids) {
        Ok(p) => p,
        Err(e) => return super::invalid(e),
    };
    let Some(author) = response(dir, "author", prompt, &[context.as_bytes(), &previous]).await?
    else {
        return Ok(2);
    };
    let prompt = match workflow::session_critic(context, &author, &ids) {
        Ok(p) => p,
        Err(e) => return super::invalid(e),
    };
    let Some(critic) = response(
        dir,
        "critic",
        prompt,
        &[context.as_bytes(), &previous, &author],
    )
    .await?
    else {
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
