//! A separate command keeps this grammar out of ordinary source evidence.
use crate::{read, MAX_BYTES};
use anyhow::Result;
use clap::Args;
use parallax_rust::fallible;
use std::path::PathBuf;

#[derive(Args)]
pub(super) struct CompareResults {
    /// Policy with ordered ok, bits and optional error outputs for each side.
    #[arg(long)]
    spec: PathBuf,
    /// Original closed Rust tuple wrapper and method.
    #[arg(long)]
    base: PathBuf,
    /// Proposed wrapper with the same interface.
    #[arg(long)]
    candidate: PathBuf,
    /// Shared declaration-only trait crate for both implementations.
    #[arg(long)]
    trait_file: Option<PathBuf>,
    /// Audit a saved comparison against every original file.
    #[arg(long)]
    audit: Option<PathBuf>,
    /// Per-query solver budget in milliseconds.
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
}

impl CompareResults {
    pub async fn run(self) -> Result<u8> {
        let (spec, base, candidate) = tokio::try_join!(
            read(&self.spec, MAX_BYTES),
            read(&self.base, MAX_BYTES),
            read(&self.candidate, MAX_BYTES)
        )?;
        let contract = match self.trait_file {
            Some(path) => Some(read(&path, MAX_BYTES).await?),
            None => None,
        };
        if let Some(path) = self.audit {
            let bytes = read(&path, 16 * MAX_BYTES).await?;
            let report = fallible::audit_with_trait(
                &bytes,
                &spec,
                &base,
                &candidate,
                contract.as_deref(),
                self.timeout_ms,
            )
            .await;
            println!("{}", serde_json::to_string_pretty(&report)?);
            return Ok(report.exit_code);
        }
        match fallible::compare_with_trait(
            &spec,
            &base,
            &candidate,
            contract.as_deref(),
            self.timeout_ms,
        )
        .await
        {
            Ok(report) => {
                println!("{}", serde_json::to_string_pretty(&report)?);
                Ok(report.exit_code)
            }
            Err(reason) => {
                eprintln!("parallax: {reason}");
                Ok(2)
            }
        }
    }
}
