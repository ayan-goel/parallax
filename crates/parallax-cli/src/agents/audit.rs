//! Check recorded advice locally. The saved document cannot select a provider.
use std::path::Path;

use anyhow::Result;
use parallax_engine::{
    policy::Outcome,
    strategy::evidence::{audit, Audit, Proposal},
    verify::evidence::parse_document,
};
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use super::manifest::Manifest;
use crate::{read, MAX_BYTES};

pub(super) async fn strategy(
    path: &Path,
    manifest: &Manifest,
    model: &[u8],
    proposal: Proposal<'_>,
    timeout: u64,
) -> Result<u8> {
    let bytes = read(path, 16 * MAX_BYTES).await?;
    let inner = match manifest.unwrap(&bytes) {
        Ok(inner) => inner,
        Err(reason) => return manifest.reject_audit("strategy_replay", &bytes, reason),
    };
    let mut result = audit(&inner, &manifest.bytes, model, proposal, timeout).await;
    result.report_sha256 = format!("{:x}", Sha256::digest(&bytes));
    manifest.print(&result)?;
    Ok(result.exit_code)
}

#[derive(Serialize)]
struct AdviceAudit {
    version: u32,
    target: &'static str,
    report_sha256: String,
    advice_sha256: String,
    release_authority: bool,
    exit_code: u8,
    saved_exit_code: Option<u8>,
    check: Option<Audit>,
    diagnostic: Option<String>,
}

pub(super) async fn advice(
    path: &Path,
    recording: &Path,
    id: &str,
    manifest: &Manifest,
    model: &[u8],
    timeout: u64,
) -> Result<u8> {
    let (saved, reply) = tokio::try_join!(read(path, 16 * MAX_BYTES), read(recording, 65536))?;
    let inner = match manifest.unwrap(&saved) {
        Ok(inner) => inner,
        Err(reason) => return manifest.reject_audit("model_advice_replay", &saved, reason),
    };
    let mut result = AdviceAudit {
        version: 1,
        target: "model_advice_replay",
        report_sha256: format!("{:x}", Sha256::digest(&saved)),
        advice_sha256: format!("{:x}", Sha256::digest(&reply)),
        release_authority: false,
        exit_code: 2,
        saved_exit_code: None,
        check: None,
        diagnostic: None,
    };
    match result
        .run(&inner, &reply, id, &manifest.bytes, model, timeout)
        .await
    {
        Ok(()) => result.exit_code = 0,
        Err(reason) => result.diagnostic = Some(reason),
    }
    manifest.print(&result)?;
    Ok(result.exit_code)
}

impl AdviceAudit {
    async fn run(
        &mut self,
        bytes: &[u8],
        reply: &[u8],
        id: &str,
        spec: &[u8],
        model: &[u8],
        timeout: u64,
    ) -> Result<(), String> {
        let mut saved = parse_document(bytes).map_err(|_| "invalid model advice report")?;
        self.saved_exit_code = saved["exit_code"].as_u64().and_then(|n| n.try_into().ok());
        let check = saved
            .get_mut("check")
            .ok_or("missing strategy check")?
            .take();
        let original = saved
            .get_mut("original")
            .ok_or("missing original attempt")?
            .take();
        // The outer attempt must be the exact one used by the strategy. The
        // nested audit independently rechecks all outcomes and assignments.
        if check["original"] != original {
            return Err("original attempt differs from the strategy".into());
        }
        let target = original["results"]
            .as_array()
            .and_then(|results| results.iter().find(|r| r["id"] == id))
            .filter(|r| r["required"] == true && r["approved"] == true)
            .ok_or("missing approved required target")?;
        let outcome = match target["outcome"].as_str() {
            Some("proven") => Outcome::Proven,
            Some("refuted") => Outcome::Refuted,
            _ => return Err("expected conclusive target".into()),
        };
        let suggestion = parallax_agents::advice::parse(reply, id, outcome)
            .map_err(|_| "invalid recorded model advice")?;
        let provider = saved["provider"]
            .as_str()
            .filter(|s| matches!(*s, "session" | "codex" | "recorded"))
            .ok_or("unknown provider")?;
        let expected = json!({
            "version":1,"target":"advice","release_authority":false,"provider":provider,
            "id":id,"original":null,"advice":suggestion,"check":null,"exit_code":check["exit_code"]
        });
        if saved != expected {
            return Err("recording, target or saved advice fields differ".into());
        }
        // Match the typed serialization used by live checks. The raw JSON map
        // in the envelope may have a different field order and digest.
        let proposal_bytes;
        let proposal = if let Some(plan) = suggestion.plan {
            proposal_bytes = serde_json::to_vec(&plan).map_err(|e| e.to_string())?;
            Proposal::Split(&proposal_bytes)
        } else {
            proposal_bytes =
                serde_json::to_vec(&suggestion.replacement).map_err(|e| e.to_string())?;
            Proposal::Repair(&proposal_bytes)
        };
        let nested = serde_json::to_vec(&check).map_err(|e| e.to_string())?;
        let result = audit(&nested, spec, model, proposal, timeout).await;
        self.exit_code = result.exit_code;
        self.check = Some(result);
        if self.exit_code != 0 {
            return Err("recorded strategy did not replay".into());
        }
        Ok(())
    }
}
