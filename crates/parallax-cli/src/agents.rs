//! Explicitly selected provider inputs and offline, JSON-only diagnostics.

mod audit;
pub(super) mod comparison;
mod manifest;
pub(super) mod rust;
mod session;

use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use parallax_agents::{
    advice::{self, InvalidRequest},
    workflow::{draft, Provider},
};
use parallax_engine::strategy;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{read, Files, MAX_BYTES};

#[derive(Args)]
pub(super) struct Review {
    /// UTF-8 rule text, up to 16 KiB.
    rule: PathBuf,
    /// Read a reply in this private directory or print the reviewer request. No Codex subprocess.
    #[arg(long)]
    session: Option<PathBuf>,
}

#[derive(Serialize)]
struct SessionReview {
    version: u32,
    target: &'static str,
    provider: &'static str,
    rule_sha256: String,
    release_authority: bool,
    exit_code: u8,
    #[serde(flatten)]
    review: parallax_agents::Review,
}

impl Review {
    pub async fn run(self) -> Result<u8> {
        let text = String::from_utf8(read(&self.rule, 16 * 1024).await?)?;
        let Some(dir) = self.session else {
            let review = parallax_agents::review(&text).await?;
            println!("{}", serde_json::to_string_pretty(&review)?);
            return Ok(0);
        };
        let prompt = match parallax_agents::session_review_prompt(&text) {
            Ok(prompt) => prompt,
            Err(error) => return invalid(error),
        };
        let Some(bytes) = session::response(&dir, "reviewer", prompt, &[text.as_bytes()]).await?
        else {
            return Ok(2);
        };
        let review = match parallax_agents::parse_review(&bytes) {
            Ok(review) => review,
            Err(error) => return invalid(error),
        };
        let report = SessionReview {
            version: 1,
            target: "rule_review",
            provider: "session",
            rule_sha256: format!("{:x}", Sha256::digest(text.as_bytes())),
            release_authority: false,
            exit_code: 0,
            review,
        };
        println!("{}", serde_json::to_string_pretty(&report)?);
        Ok(0)
    }
}

#[derive(Args)]
pub(super) struct Inspect {
    #[arg(long)]
    spec: PathBuf,
    #[arg(long)]
    source: PathBuf,
    /// Include exact source spans and branch conditions in inspection v2.
    #[arg(long)]
    spans: bool,
    /// Inspection v3 with spans and reached comparisons. Supply one JSON object of string inputs.
    #[arg(long)]
    inputs: Option<String>,
}

impl Inspect {
    pub async fn run(self) -> Result<u8> {
        let spec = read(&self.spec, MAX_BYTES).await?;
        let source = read(&self.source, MAX_BYTES).await?;
        let result = if let Some(text) = self.inputs {
            // Duplicate assignments could change the branch silently under
            // ordinary JSON map decoding, including escaped aliases.
            let values = parallax_engine::verify::evidence::parse_document(text.as_bytes())
                .and_then(|doc| serde_json::from_value(doc).map_err(|e| e.to_string()));
            values
                .and_then(|inputs| parallax_rust::inspect::inspect_at(&spec, &source, &inputs))
                .map(|report| serde_json::to_string_pretty(&report))
        } else if self.spans {
            parallax_rust::inspect::inspect_with_spans(&spec, &source)
                .map(|report| serde_json::to_string_pretty(&report))
        } else {
            parallax_rust::inspect::inspect(&spec, &source)
                .map(|report| serde_json::to_string_pretty(&report))
        };
        match result {
            Ok(report) => {
                println!("{}", report?);
                Ok(0)
            }
            Err(e) => invalid(e),
        }
    }
}

fn invalid(message: impl std::fmt::Display) -> Result<u8> {
    eprintln!("parallax: {message}");
    Ok(2)
}

#[derive(Args)]
pub(super) struct Draft {
    /// UTF-8 text including intent, source, documentation or examples, up to 16 KiB.
    #[arg(long)]
    context: PathBuf,
    /// Read task-specific replies from an existing private directory. Print missing requests.
    #[arg(long, conflicts_with_all=["codex","recorded","critique"])]
    session: Option<PathBuf>,
    /// With --session, keep every prior v1 proposal ID and allow new claims.
    #[arg(long, requires = "session", conflicts_with_all = ["codex", "recorded", "critique"])]
    retain_ids: Option<PathBuf>,
    /// With --session, preserve IDs, scope and the ordered typed interface of this v1 proposal.
    #[arg(long, requires_all = ["session", "previous_context"], conflicts_with_all = ["retain_ids", "codex", "recorded", "critique"])]
    revise: Option<PathBuf>,
    /// Original context for validating the --revise proposal. Kept local.
    #[arg(long, requires = "revise", conflicts_with_all = ["retain_ids", "codex", "recorded", "critique"])]
    previous_context: Option<PathBuf>,
    /// Offline v1 proposal, checked against this context.
    #[arg(long, requires = "critique", required_unless_present_any = ["codex", "session"])]
    recorded: Option<PathBuf>,
    /// Independent recorded findings, ambiguities and boundary cases.
    #[arg(long, requires = "recorded")]
    critique: Option<PathBuf>,
    /// Send the context to two Codex sessions. Consumes ChatGPT usage.
    #[arg(long, conflicts_with_all=["recorded","critique"])]
    codex: bool,
}

impl Draft {
    pub async fn run(self) -> Result<u8> {
        let context = String::from_utf8(read(&self.context, 16384).await?)?;
        if let Some(dir) = self.session {
            let prior = match (self.revise, self.previous_context) {
                (Some(proposal), Some(text)) => session::Prior::Revision(proposal, text),
                (None, None) => session::Prior::Ids(self.retain_ids),
                _ => return invalid("revision requires both prior files"),
            };
            return session::draft(&context, &dir, prior).await;
        }
        let result = if let (Some(proposal), Some(critique)) = (self.recorded, self.critique) {
            let proposal = read(&proposal, 65536).await?;
            let critique = read(&critique, 65536).await?;
            match draft(
                &context,
                Provider::Recorded {
                    proposal: &proposal,
                    critique: &critique,
                },
            )
            .await
            {
                Ok(value) => value,
                Err(e) => return invalid(e),
            }
        } else if self.codex {
            draft(&context, Provider::Codex).await?
        } else {
            return invalid("choose recorded inputs or explicitly request Codex");
        };
        println!("{}", serde_json::to_string_pretty(&result)?);
        Ok(0)
    }
}

#[derive(Args)]
pub(super) struct Split {
    #[command(flatten)]
    files: Files,
    /// Include reset and transition obligations from the original system. JSON v2.
    #[arg(long)]
    system: Option<PathBuf>,
    /// Proposed Boolean case predicates for a required ID.
    #[arg(long)]
    plan: PathBuf,
    /// Replay an existing strategy diagnostic using the same original inputs.
    #[arg(long)]
    audit: Option<PathBuf>,
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
}

impl Split {
    pub async fn run(self) -> Result<u8> {
        let (spec, model) = self.files.read().await?;
        let manifest = match manifest::Manifest::prepare(spec, self.system.as_deref()).await? {
            Ok(manifest) => manifest,
            Err(reason) => return invalid(reason),
        };
        let plan = read(&self.plan, MAX_BYTES).await?;
        if let Some(path) = self.audit {
            return audit::strategy(
                &path,
                &manifest,
                &model,
                strategy::evidence::Proposal::Split(&plan),
                self.timeout_ms,
            )
            .await;
        }
        match strategy::split(&manifest.bytes, &model, &plan, self.timeout_ms).await {
            Ok(report) => {
                manifest.print(&report)?;
                Ok(report.exit_code)
            }
            Err(e) => invalid(e),
        }
    }
}

#[derive(Args)]
pub(super) struct Repair {
    #[command(flatten)]
    files: Files,
    /// Include reset and transition obligations from the original system. JSON v2.
    #[arg(long)]
    system: Option<PathBuf>,
    /// Candidate model containing one changed binding value.
    #[arg(long)]
    replacement: PathBuf,
    /// Replay an existing strategy diagnostic using the same original inputs.
    #[arg(long)]
    audit: Option<PathBuf>,
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
}

impl Repair {
    pub async fn run(self) -> Result<u8> {
        let (spec, model) = self.files.read().await?;
        let manifest = match manifest::Manifest::prepare(spec, self.system.as_deref()).await? {
            Ok(manifest) => manifest,
            Err(reason) => return invalid(reason),
        };
        let replacement = read(&self.replacement, MAX_BYTES).await?;
        if let Some(path) = self.audit {
            return audit::strategy(
                &path,
                &manifest,
                &model,
                strategy::evidence::Proposal::Repair(&replacement),
                self.timeout_ms,
            )
            .await;
        }
        match strategy::repair(&manifest.bytes, &model, &replacement, self.timeout_ms).await {
            Ok(report) => {
                manifest.print(&report)?;
                Ok(report.exit_code)
            }
            Err(e) => invalid(e),
        }
    }
}

#[derive(Args)]
pub(super) struct Advise {
    #[command(flatten)]
    files: Files,
    /// Approved required claim to target.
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
        if let Some(path) = &self.audit {
            let Some(reply) = &self.recorded else {
                return invalid("model advice audit requires --recorded");
            };
            return audit::advice(path, reply, &self.id, &spec, &model, self.timeout_ms).await;
        }
        let baseline = match strategy::Baseline::check(&spec, &model, self.timeout_ms).await {
            Ok(r) => r,
            Err(e) => return invalid(e),
        };
        let original = baseline.report();
        let mut report = serde_json::json!({
            "version":1,"target":"advice","release_authority":false,
            "provider":if self.codex{"codex"}else if self.session.is_some(){"session"}else{"recorded"},
            "id":self.id,"original":original,"advice":null,"check":null,
        });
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
                match parallax_agents::advice::session_prompt(&spec, &model, original, &self.id) {
                    Ok(p) => p,
                    Err(e) => return advice_error(report, 2, e),
                };
            match session::response(
                &dir,
                "advisor",
                prompt,
                &[&spec, &model, &self.timeout_ms.to_be_bytes()],
            )
            .await
            {
                Ok(Some(bytes)) => Some(bytes),
                Ok(None) => return Ok(2),
                Err(e) => return advice_error(report, 3, format!("{e:#}")),
            }
        } else if self.codex {
            None
        } else {
            return invalid("select a recording, session or Codex");
        };
        let advice = match advice::propose(&spec, &model, original, &self.id, recording.as_deref())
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
