use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use parallax_engine::impact::{analyze, ImpactReport};

use crate::{read, revisions::impact as committed, Format, MAX_BYTES};
use parallax_engine::system::obligations;
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Args)]
pub(super) struct Impact {
    #[command(flatten)]
    revisions: committed::Selection,
    /// Approved manifest for the original model.
    #[arg(long)]
    pub(crate) spec: PathBuf,
    /// Freeze this system across both models. Include both induction obligations.
    #[arg(long)]
    pub(crate) system: Option<PathBuf>,
    /// Optional changed manifest. Defaults to the original.
    #[arg(long)]
    after_spec: Option<PathBuf>,
    /// Original model. Use a path relative to the repository root with Git.
    #[arg(long)]
    pub(crate) before: PathBuf,
    /// Proposed model. Supply its new path after a rename.
    #[arg(long)]
    pub(crate) after: PathBuf,
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}

impl Impact {
    pub async fn run(self) -> Result<u8> {
        if self.revisions.requested() {
            return self.committed().await;
        }
        let (spec, before, after) = tokio::try_join!(
            read(&self.spec, MAX_BYTES),
            read(&self.before, MAX_BYTES),
            read(&self.after, MAX_BYTES),
        )?;
        let changed = match self.after_spec {
            Some(path) => Some(read(&path, MAX_BYTES).await?),
            None => None,
        };
        let revised = changed.as_deref().unwrap_or(&spec);
        let state = if let Some(path) = self.system {
            let system = read(&path, MAX_BYTES).await?;
            match StateInputs::new(&spec, revised, &system) {
                Ok(inputs) => Some(inputs),
                Err(reason) => {
                    eprintln!("parallax: {reason}");
                    return Ok(2);
                }
            }
        } else {
            None
        };
        let (old, new) = match &state {
            Some(inputs) => (inputs.before.as_slice(), inputs.after.as_slice()),
            None => (spec.as_slice(), revised),
        };
        let report = match analyze(old, &before, new, &after, self.timeout_ms).await {
            Ok(report) => report,
            Err(e) => {
                eprintln!("parallax: {e}");
                return Ok(2);
            }
        };
        let code = exit_code(&report);
        match (self.format, state) {
            (Format::Json, Some(inputs)) => {
                let result = StateImpact {
                    version: 1,
                    target: "state_impact",
                    release_authority: false,
                    exit_code: code,
                    before_spec_sha256: digest(&spec),
                    after_spec_sha256: digest(revised),
                    system_sha256: inputs.system_sha256,
                    impact: report,
                };
                println!("{}", serde_json::to_string_pretty(&result)?);
            }
            (Format::Json, None) => println!("{}", serde_json::to_string_pretty(&report)?),
            (Format::Text, inputs) => {
                if let Some(inputs) = inputs {
                    println!(
                        "State impact · fixed system {} · no release authority",
                        inputs.system_sha256
                    );
                }
                summary(&report, false);
            }
        }
        Ok(code)
    }
    async fn committed(&self) -> Result<u8> {
        let files = match self.revisions.load(self).await {
            Ok(files) => files,
            Err((code, reason)) => {
                eprintln!("parallax: {reason}");
                return Ok(code);
            }
        };
        let manifest = if let Some(system) = &files.system {
            match obligations(&files.spec, system) {
                Ok(spec) if spec.len() as u64 <= MAX_BYTES => spec,
                Ok(_) => {
                    eprintln!("parallax: expanded manifest exceeds 1 MiB");
                    return Ok(2);
                }
                Err(e) => {
                    eprintln!("parallax: {}", committed::literal(&e));
                    return Ok(2);
                }
            }
        } else {
            files.spec
        };
        let report = match analyze(
            &manifest,
            &files.before,
            &manifest,
            &files.after,
            self.timeout_ms,
        )
        .await
        {
            Ok(report) => report,
            Err(e) => {
                eprintln!("parallax: {}", committed::literal(&e));
                return Ok(2);
            }
        };
        let code = exit_code(&report);
        match self.format {
            Format::Json => files.objects.print(&report, code)?,
            Format::Text => {
                files.objects.summary();
                summary(&report, true);
            }
        }
        Ok(code)
    }
}

#[derive(Serialize)]
struct StateImpact {
    version: u32,
    target: &'static str,
    release_authority: bool,
    exit_code: u8,
    before_spec_sha256: String,
    after_spec_sha256: String,
    system_sha256: String,
    impact: ImpactReport,
}

struct StateInputs {
    system_sha256: String,
    before: Vec<u8>,
    after: Vec<u8>,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl StateInputs {
    fn new(spec: &[u8], revised: &[u8], system: &[u8]) -> Result<Self, String> {
        // Use a single state/event partition for both runs. Different system
        // assumptions could make unchanged expressions incomparable.
        let before = obligations(spec, system).map_err(|e| format!("before: {e}"))?;
        let after = obligations(revised, system).map_err(|e| format!("after: {e}"))?;
        if before.len().max(after.len()) as u64 > MAX_BYTES {
            return Err("expanded state manifest exceeds 1 MiB".into());
        }
        Ok(Self {
            system_sha256: digest(system),
            before,
            after,
        })
    }
}

fn exit_code(report: &ImpactReport) -> u8 {
    // The diagnostic describes two completed runs. A confirmed regression
    // is a useful comparison, while a contradicted prediction invalidates it.
    if report.before.exit_code == 3
        || report.after.exit_code == 3
        || report
            .claims
            .iter()
            .any(|c| c.prediction_validated == Some(false))
    {
        return 3;
    }
    if report.before.exit_code == 2 || report.after.exit_code == 2 {
        2
    } else {
        0
    }
}

fn summary(report: &ImpactReport, git: bool) {
    let display = |s: &str| {
        if git {
            committed::literal(s)
        } else {
            s.to_owned()
        }
    };
    println!(
        "Impact only · fresh runs · {:?} → {:?} · {} + {} solver calls",
        report.before.decision,
        report.after.decision,
        report.before_solver_calls,
        report.after_solver_calls
    );
    for run in [&report.before, &report.after] {
        if let Some(reason) = &run.diagnostic {
            println!("{}", display(reason));
        }
    }
    for claim in &report.claims {
        println!(
            "{} r{} · {:?} · {:?} · {}",
            display(&claim.id),
            claim.revision,
            claim.action,
            claim.outcome,
            display(&claim.reason)
        );
        if !claim.path.is_empty() {
            println!(
                "  {}",
                claim
                    .path
                    .iter()
                    .map(|s| display(s))
                    .collect::<Vec<_>>()
                    .join(" → ")
            );
        }
        if claim.prediction_validated == Some(false) {
            println!("  Fresh evidence contradicts the prediction.");
        }
    }
    for removed in &report.removed {
        println!("{} · removed", display(removed));
    }
}
