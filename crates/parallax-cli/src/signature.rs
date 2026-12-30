//! Verify detached approvals against an externally protected policy.
//! This module handles public keys only. The local operator selects the policy.

use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use clap::Args;
use ed25519_dalek::{Signature, VerifyingKey};
use parallax_engine::approval::{check, Receipt};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{read, Files, MAX_BYTES};

#[derive(Args)]
pub(super) struct ApprovalMessage {
    #[command(flatten)]
    files: Files,
    /// Exact v1 review record for the approved manifest and model.
    #[arg(long)]
    approval_record: PathBuf,
    /// Protected current policy, including authorized roles and public keys.
    #[arg(long)]
    approval_policy: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    version: u32,
    project: String,
    revision: u64,
    author: String,
    reviewer: String,
    author_key: String,
    reviewer_key: String,
    not_before: u64,
    expires_at: u64,
    revoked: bool,
}

#[derive(Serialize)]
pub(super) struct Authorization {
    version: u32,
    project: String,
    revision: u64,
    policy_sha256: String,
    signature_sha256: String,
    checked_at: u64,
    expires_at: u64,
    release_authority: bool,
}

fn key(hex: &str) -> Result<VerifyingKey, String> {
    if hex.len() != 64 || !hex.bytes().all(|c| matches!(c,b'0'..=b'9'|b'a'..=b'f')) {
        return Err("expected a lowercase hex Ed25519 verification key".into());
    }
    let mut bytes = [0u8; 32];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(|_| "invalid public key")?;
    }
    let key = VerifyingKey::from_bytes(&bytes).map_err(|_| "invalid Ed25519 key")?;
    if key.is_weak() {
        return Err("weak verification key".into());
    }
    Ok(key)
}

fn now() -> anyhow::Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

struct Message {
    policy: Policy,
    digest: String,
    reviewer: VerifyingKey,
    text: String,
}

impl Message {
    fn prepare(receipt: &Receipt, bytes: &[u8], time: u64) -> Result<Self, String> {
        if bytes.trim_ascii_start().first() != Some(&b'{') {
            return Err("expected a policy object".into());
        }
        let policy: Policy =
            serde_json::from_slice(bytes).map_err(|_| "invalid approval policy")?;
        if policy.version != 1 || policy.revision == 0 || policy.project.trim().is_empty() {
            return Err("expected a named v1 project policy with a positive revision".into());
        }
        if policy.revoked || time < policy.not_before || time >= policy.expires_at {
            return Err("review authority revoked or outside its validity window".into());
        }
        // Record handles have already been normalized and checked for
        // independence. Only the trusted policy may assign keys to these IDs.
        if policy.author != receipt.author || policy.reviewer != receipt.reviewer {
            return Err("review roles differ from protected policy".into());
        }
        let reviewer = key(&policy.reviewer_key)?;
        if reviewer == key(&policy.author_key)? {
            return Err("the author and reviewer cannot share a key".into());
        }
        let digest = format!("{:x}", Sha256::digest(bytes));
        let text = format!(
            "parallax-approval-v1\n{digest}\n{}\n",
            receipt.record_sha256
        );
        Ok(Self {
            policy,
            digest,
            reviewer,
            text,
        })
    }
}

impl ApprovalMessage {
    pub async fn run(self) -> anyhow::Result<u8> {
        let (spec, model) = self.files.read().await?;
        let record = read(&self.approval_record, MAX_BYTES).await?;
        let policy = read(&self.approval_policy, MAX_BYTES).await?;
        let time = now()?;
        match check(&spec, &model, &record).and_then(|r| Message::prepare(&r, &policy, time)) {
            Ok(message) => {
                print!("{}", message.text);
                Ok(0)
            }
            Err(e) => {
                eprintln!("parallax: {e}");
                Ok(2)
            }
        }
    }
}

pub(super) struct Signed {
    policy: Vec<u8>,
    signature: Vec<u8>,
    checked_at: u64,
}

impl Signed {
    pub async fn load(
        policy: &std::path::Path,
        signature: &std::path::Path,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            policy: read(policy, MAX_BYTES).await?,
            signature: read(signature, MAX_BYTES).await?,
            checked_at: now()?,
        })
    }

    /// Require the policy to authorize the check both now and at the claimed
    /// time. The saved time is descriptive and cannot establish historical use.
    pub fn replay(&self, receipt: &Receipt, at: u64) -> Result<Authorization, String> {
        let mut current = self.verify(receipt)?;
        if at > self.checked_at {
            return Err("approval check time is in the future".into());
        }
        Message::prepare(receipt, &self.policy, at)?;
        current.checked_at = at;
        Ok(current)
    }

    pub fn verify(&self, receipt: &Receipt) -> Result<Authorization, String> {
        let msg = Message::prepare(receipt, &self.policy, self.checked_at)?;
        let signature = Signature::from_slice(&self.signature)
            .map_err(|_| "expected a raw 64-byte Ed25519 signature")?;
        msg.reviewer
            .verify_strict(msg.text.as_bytes(), &signature)
            .map_err(|_| "approval signature rejected")?;
        Ok(Authorization {
            version: 1,
            project: msg.policy.project,
            revision: msg.policy.revision,
            policy_sha256: msg.digest,
            signature_sha256: format!("{:x}", Sha256::digest(&self.signature)),
            checked_at: self.checked_at,
            expires_at: msg.policy.expires_at,
            release_authority: false,
        })
    }
}
