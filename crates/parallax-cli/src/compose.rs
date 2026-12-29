use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use parallax_engine::{
    composition::check_with,
    verify::{CacheOptions, Report},
};

use crate::{read, Format, MAX_BYTES};

#[derive(Args)]
pub(super) struct Compose {
    /// Reviewed interface, argument restrictions and allowed results.
    #[arg(long)]
    contract: PathBuf,
    /// Implementation model checked afresh on every invocation.
    #[arg(long)]
    callee: PathBuf,
    /// Caller with one unconditional call.
    #[arg(long)]
    caller: PathBuf,
    /// Trusted private store for downstream proofs only.
    #[arg(long)]
    cache_dir: Option<PathBuf>,
    #[arg(long, requires = "cache_dir")]
    fresh: bool,
    /// Retry an abstract violation using the exact implementation and original caller claims.
    #[arg(long)]
    refine: bool,
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}

impl Compose {
    pub async fn run(self) -> Result<u8> {
        let (contract, callee, caller) = tokio::try_join!(
            read(&self.contract, MAX_BYTES),
            read(&self.callee, MAX_BYTES),
            read(&self.caller, MAX_BYTES)
        )?;
        let cache = self.cache_dir.as_deref().map(|dir| CacheOptions {
            dir,
            fresh: self.fresh,
        });
        let comparison = check_with(
            &contract,
            &callee,
            &caller,
            self.timeout_ms,
            cache,
            self.refine,
        )
        .await;
        let report = match comparison {
            Ok(report) => report,
            Err(e) => {
                eprintln!("parallax: {e}");
                return Ok(2);
            }
        };
        match self.format {
            Format::Json => println!("{}", serde_json::to_string_pretty(&report)?),
            Format::Text => {
                println!(
                    "{:?} (exit {}) · one modeled call",
                    report.decision, report.exit_code
                );
                if let Some(reason) = &report.diagnostic {
                    println!("{reason}");
                }
                stage("Callee", &report.callee)?;
                stage("Call site", &report.precondition)?;
                if let Some(caller) = &report.abstract_caller {
                    stage("Abstract caller", caller)?;
                }
                if let Some(caller) = &report.concrete_caller {
                    stage("Inlined caller", caller)?;
                }
                for item in &report.blocked {
                    println!("{} · not run · {}", item.id, item.reason);
                }
            }
        }
        Ok(report.exit_code)
    }
}

pub(super) fn stage(label: &str, report: &Report) -> Result<()> {
    println!("{label} · {:?}", report.decision);
    if let Some(message) = &report.diagnostic {
        println!("  {message}");
    }
    for finding in &report.results {
        let source = if finding.cache.as_ref().is_some_and(|entry| entry.reused) {
            "reused"
        } else {
            "fresh"
        };
        println!(
            "  {} · {:?} · {source}",
            finding.requirement.id, finding.outcome
        );
        if let Some(reason) = &finding.reason {
            println!("  {reason}");
        }
        if let Some(w) = &finding.witness {
            println!(
                "  {} → {}",
                serde_json::to_string(&w.inputs)?,
                serde_json::to_string(&w.outputs)?
            );
        }
    }
    Ok(())
}
