//! Read a fixed source inventory as data. No Cargo build or project execution.
use crate::{read, MAX_BYTES};
use anyhow::Result;
use clap::Args;
use parallax_rust::modules;
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Args)]
pub(super) struct CheckModule {
    /// Local checkout of the reviewed module snapshot.
    #[arg(long)]
    root: PathBuf,
    /// Independently collected observations from the original Rust libraries.
    #[arg(long)]
    observations: PathBuf,
    /// Select the reviewed proof domain.
    #[arg(long,value_parser=["identity","amounts","percentage","percentage-rule","percentage-json"])]
    contract: String,
    /// Recompute source selection and observations and replay a saved module report.
    #[arg(long)]
    audit: Option<PathBuf>,
    /// Budget for each solver query in milliseconds.
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
}

impl CheckModule {
    pub async fn run(self) -> Result<u8> {
        let mut files = BTreeMap::new();
        // The fixed paths may never select a device, pipe, or symlink outside
        // the source tree. Content is checked again before parsing.
        for &(name, _) in modules::FILES {
            let mut path = self.root.clone();
            for component in name.split('/') {
                path.push(component);
                if tokio::fs::symlink_metadata(&path).await?.is_symlink() {
                    eprintln!("parallax: symlink in module inventory");
                    return Ok(2);
                }
            }
            if !tokio::fs::metadata(&path).await?.is_file() {
                eprintln!("parallax: expected regular module files");
                return Ok(2);
            }
            files.insert(name.to_owned(), read(&path, MAX_BYTES).await?);
        }
        let native = read(&self.observations, 65536).await?;
        if let Some(path) = self.audit {
            let saved = read(&path, 16 * MAX_BYTES).await?;
            let replay =
                modules::audit::audit(files, self.contract, &native, &saved, self.timeout_ms).await;
            println!("{}", serde_json::to_string_pretty(&replay)?);
            return Ok(replay.exit_code);
        }
        let report = match modules::check(files, self.contract, &native, self.timeout_ms).await {
            Ok(report) => report,
            Err(reason) => {
                eprintln!("parallax: {reason}");
                return Ok(2);
            }
        };
        println!("{}", serde_json::to_string_pretty(&report)?);
        Ok(report.exit_code)
    }
}
