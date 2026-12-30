//! An explicit trusted baseline protects CI from approvals copied into a proposal.
use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::Args;
use parallax_engine::review::{compare, ReviewReport};

use crate::{read, Format, MAX_BYTES};

#[derive(Args)]
pub(super) struct ReviewSpec {
    #[command(flatten)]
    revisions: crate::revisions::policy::Selection,
    /// Trusted system defining state, events and invariant. With --base use its path in the base commit.
    #[arg(long, requires = "system")]
    baseline_system: Option<PathBuf>,
    /// Proposed system. With --candidate use its path in the candidate commit.
    #[arg(long, requires = "baseline_system")]
    system: Option<PathBuf>,
    /// Independently trusted manifest. With --base use a repository-relative path.
    #[arg(long)]
    baseline_spec: PathBuf,
    /// Proposed manifest. With --candidate use a repository-relative path.
    #[arg(long)]
    spec: PathBuf,
    /// Audit saved JSON against the same independent inputs, without issuing approval.
    #[arg(long)]
    audit: Option<PathBuf>,
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}

impl ReviewSpec {
    pub async fn run(self) -> Result<u8> {
        if let (Some(old), Some(new)) = (&self.baseline_system, &self.system) {
            if self.revisions.requested() {
                use crate::revisions::policy::state::Paths;
                let saved = match &self.audit {
                    Some(path) => Some(read(path, 16 * MAX_BYTES).await?),
                    None => None,
                };
                return self
                    .revisions
                    .state(
                        Paths {
                            spec: &self.baseline_spec,
                            system: old,
                        },
                        Paths {
                            spec: &self.spec,
                            system: new,
                        },
                        saved.as_deref(),
                        self.timeout_ms,
                        self.format,
                    )
                    .await;
            }
            return self.state(old, new).await;
        }
        if let Some(path) = &self.audit {
            let saved = read(path, 16 * MAX_BYTES).await?;
            if self.revisions.requested() {
                return self
                    .revisions
                    .audit(
                        &self.baseline_spec,
                        &self.spec,
                        self.timeout_ms,
                        self.format,
                        &saved,
                    )
                    .await;
            }
            let (base, proposal) = tokio::try_join!(
                read(&self.baseline_spec, MAX_BYTES),
                read(&self.spec, MAX_BYTES)
            )?;
            let checked =
                parallax_engine::review::evidence::audit(&saved, &base, &proposal, self.timeout_ms)
                    .await;
            match self.format {
                Format::Text => audit_summary(&checked),
                Format::Json => println!("{}", serde_json::to_string_pretty(&checked)?),
            }
            return Ok(checked.exit_code);
        }
        if self.revisions.requested() {
            return self
                .revisions
                .run(
                    &self.baseline_spec,
                    &self.spec,
                    self.timeout_ms,
                    self.format,
                )
                .await;
        }
        let proposal = read(&self.spec, MAX_BYTES).await?;
        let comparison = check(&self.baseline_spec, &proposal, self.timeout_ms).await?;
        let Some(report) = comparison else {
            return Ok(2);
        };
        match self.format {
            Format::Text => summary(&report)?,
            Format::Json => println!("{}", serde_json::to_string_pretty(&report)?),
        }
        Ok(report.exit_code)
    }
    async fn state(&self, old: &Path, new: &Path) -> Result<u8> {
        let (base, before, proposal, after) = tokio::try_join!(
            read(&self.baseline_spec, MAX_BYTES),
            read(old, MAX_BYTES),
            read(&self.spec, MAX_BYTES),
            read(new, MAX_BYTES)
        )?;
        let pair =
            match parallax_engine::system::review::Pair::new(&base, &before, &proposal, &after) {
                Ok(pair) => pair,
                Err(e) => {
                    eprintln!("parallax: {e}");
                    return Ok(2);
                }
            };
        if let Some(path) = &self.audit {
            let saved = read(path, 16 * MAX_BYTES).await?;
            let audit = pair.audit(&saved, self.timeout_ms).await;
            match self.format {
                Format::Json => println!("{}", serde_json::to_string_pretty(&audit)?),
                Format::Text => {
                    println!(
                        "State review replay · exit {} · no approval or release authority",
                        audit.exit_code
                    );
                    if let Some(code) = audit.saved_exit_code {
                        println!("Saved state review exit  {code}");
                    }
                    if let Some(msg) = audit.diagnostic {
                        println!("{msg}");
                    }
                    if let Some(inner) = audit.review {
                        println!("Symbolic queries replayed  {}", inner.queries_replayed);
                    }
                }
            }
            return Ok(audit.exit_code);
        }
        let result = match pair.compare(self.timeout_ms).await {
            Ok(report) => report,
            Err(reason) => {
                eprintln!("parallax: {reason}");
                return Ok(2);
            }
        };
        match self.format {
            Format::Json => println!("{}", serde_json::to_string_pretty(&result)?),
            Format::Text => state_summary(&result)?,
        }
        Ok(result.exit_code)
    }
}

pub(crate) fn state_summary(result: &parallax_engine::system::review::Review) -> Result<()> {
    let status = match result.exit_code {
        0 => "Approval retained",
        2 => "Review required",
        _ => "Review error",
    };
    println!("{status} · state policy · exit {}", result.exit_code);
    if !result.system_changes.is_empty() {
        println!(
            "Changed system fields  {}",
            result.system_changes.join(", ")
        );
    }
    details(&result.review)
}

pub(super) async fn check(
    path: &Path,
    proposal: &[u8],
    timeout_ms: u64,
) -> Result<Option<ReviewReport>> {
    let baseline = read(path, MAX_BYTES).await?;
    Ok(match compare(&baseline, proposal, timeout_ms).await {
        Ok(report) => Some(report),
        Err(e) => {
            eprintln!("parallax: {e}");
            None
        }
    })
}

pub(super) fn summary(report: &ReviewReport) -> Result<()> {
    let status = match report.exit_code {
        0 => "Approval retained",
        2 => "Review required",
        _ => "Review error",
    };
    println!("{status} · specification only · exit {}", report.exit_code);
    details(report)
}

fn details(report: &ReviewReport) -> Result<()> {
    if let Some(message) = &report.diagnostic {
        println!("{message}");
    }
    for claim in report.claims.iter().filter(|c| !c.approval_retained) {
        println!("{} · no retained approval · {:?}", claim.id, claim.changes);
        for check in &claim.checks {
            println!("  {} · {}", check.purpose, check.status);
            if let Some(reason) = &check.reason {
                println!("    {reason}");
            }
            if let Some(w) = &check.witness {
                println!("    Inputs  {}", serde_json::to_string(&w.inputs)?);
                println!(
                    "    Symbolic observations  {}",
                    serde_json::to_string(&w.outputs)?
                );
                println!(
                    "    Before {} → after {}",
                    serde_json::to_string(&w.before)?,
                    serde_json::to_string(&w.after)?
                );
            }
        }
    }
    Ok(())
}

pub(super) fn audit_summary(audit: &parallax_engine::review::evidence::Audit) {
    println!(
        "Policy review replay · exit {} · no approval or release authority",
        audit.exit_code
    );
    if let Some(code) = audit.saved_exit_code {
        println!("Saved review exit  {code}");
    }
    println!("Symbolic witnesses checked  {}", audit.witnesses_checked);
    println!(
        "Solver agreement  {} · {} queries",
        audit.solver_agreement, audit.queries_replayed
    );
    if let Some(reason) = &audit.diagnostic {
        println!("  {reason}");
    }
}
