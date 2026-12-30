//! Bind one suggestion to the original attempt before checking any follow-up.
use super::{audit, invalid, manifest::Manifest, session};
use crate::{read, Files};
use anyhow::Result;
use clap::Args;
use parallax_agents::advice::{self, InvalidRequest};
use parallax_engine::strategy;
use std::path::PathBuf;

#[derive(Args)]
pub(crate) struct Advise {
    #[command(flatten)]
    files: Files,
    /// Include the original system's reset and transition claims in advice and verification. JSON v2.
    #[arg(long)]
    system: Option<PathBuf>,
    /// Approved required claim to target, including IND-BASE or IND-STEP with --system.
    #[arg(long)]
    id: String,
    /// Read task-specific replies from an existing private directory. Print missing requests.
    #[arg(long, conflicts_with_all=["codex","recorded"])]
    session: Option<PathBuf>,
    /// Recorded hints and a proposed case split or single-binding edit.
    #[arg(long, required_unless_present_any = ["codex", "session"])]
    recorded: Option<PathBuf>,
    /// Audit a saved advice report against a separate --recorded reply. No provider access.
    #[arg(long,requires="recorded",conflicts_with_all=["session","codex"])]
    audit: Option<PathBuf>,
    /// Send the model, manifest, target outcome and witness to Codex. Consumes ChatGPT usage.
    #[arg(long, conflicts_with = "recorded")]
    codex: bool,
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
}

impl Advise {
    pub async fn run(self) -> Result<u8> {
        let (spec, model) = self.files.read().await?;
        let manifest = match Manifest::prepare(spec, self.system.as_deref()).await? {
            Ok(manifest) => manifest,
            Err(reason) => return invalid(reason),
        };
        let spec = manifest.bytes.as_slice();
        if let Some(path) = &self.audit {
            let Some(reply) = &self.recorded else {
                return invalid("model advice audit requires --recorded");
            };
            return audit::advice(path, reply, &self.id, &manifest, &model, self.timeout_ms).await;
        }
        let baseline = match strategy::Baseline::check(spec, &model, self.timeout_ms).await {
            Ok(r) => r,
            Err(e) => return invalid(e),
        };
        let original = baseline.report();
        let mut report = serde_json::json!({
            "version":1,"target":"advice","release_authority":false,
            "provider":if self.codex{"codex"}else if self.session.is_some(){"session"}else{"recorded"},
            "id":self.id,"original":original,"advice":null,"check":null,
        });
        manifest.stamp(&mut report);
        // Capture the verification evidence before any provider I/O. Only an
        // explicit --codex may pass None to propose and start a live request.
        let recording = if original.exit_code == 3 {
            return advice_error(report, 3, "original verification failed to execute");
        } else if let Some(path) = self.recorded {
            match read(&path, 65536).await {
                Ok(bytes) => Some(bytes),
                Err(e) => return advice_error(report, 3, format!("{e:#}")),
            }
        } else if let Some(dir) = self.session {
            let prompt =
                match parallax_agents::advice::session_prompt(spec, &model, original, &self.id) {
                    Ok(p) => p,
                    Err(e) => return advice_error(report, 2, e),
                };
            let timeout = self.timeout_ms.to_be_bytes();
            let binding = manifest.session_binding();
            let mut parts = vec![spec, &model, &timeout];
            parts.extend(binding.as_deref());
            match session::response(&dir, "advisor", prompt, &parts).await {
                Ok(Some(bytes)) => Some(bytes),
                Ok(None) => return Ok(2),
                Err(e) => return advice_error(report, 3, format!("{e:#}")),
            }
        } else if self.codex {
            None
        } else {
            return invalid("select a recording, session or Codex");
        };
        let advice = match advice::propose(spec, &model, original, &self.id, recording.as_deref())
            .await
        {
            Err(e) if self.codex && !e.is::<InvalidRequest>() => return advice_error(report, 3, e),
            Err(e) => return advice_error(report, 2, e),
            Ok(advice) => advice,
        };
        report["advice"] = serde_json::to_value(&advice)?;
        let check = if let Some(plan) = advice.plan {
            baseline
                .split(&serde_json::to_vec(&plan)?)
                .await
                .map(|r| (r.exit_code, serde_json::to_value(r)))
        } else {
            baseline
                .repair(&serde_json::to_vec(&advice.replacement)?)
                .await
                .map(|r| (r.exit_code, serde_json::to_value(r)))
        };
        let (code, value) = match check {
            Ok(result) => result,
            Err(e) => return advice_error(report, 2, e),
        };
        report["check"] = value?;
        finish_advice(report, code)
    }
}

fn advice_error(
    mut report: serde_json::Value,
    code: u8,
    diagnostic: impl std::fmt::Display,
) -> Result<u8> {
    report["diagnostic"] = diagnostic.to_string().into();
    finish_advice(report, code)
}

fn finish_advice(mut report: serde_json::Value, code: u8) -> Result<u8> {
    report["exit_code"] = code.into();
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(code)
}
