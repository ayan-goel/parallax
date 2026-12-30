use std::{io::Write, path::PathBuf};

use anyhow::Result;
use clap::Args;
use parallax_engine::composition::graph::assemble::{assemble, identity};

use crate::{read, MAX_BYTES};

#[derive(Args)]
pub(super) struct Assemble {
    /// Graph wiring with contract IDs, revisions and digests.
    #[arg(long, required_unless_present = "identity")]
    wiring: Option<PathBuf>,
    /// Supply each contract and implementation exactly once, in any order.
    #[arg(long = "module", required = true)]
    modules: Vec<PathBuf>,
    /// Print the typed contract identity of one module for wiring authors.
    #[arg(long, conflicts_with = "wiring")]
    identity: bool,
}

impl Assemble {
    pub async fn run(self) -> Result<u8> {
        if self.modules.len() > 16 || (self.identity && self.modules.len() != 1) {
            eprintln!("parallax: expected one module for identity or 1 to 16 for assembly");
            return Ok(2);
        }
        let mut modules = Vec::new();
        for path in &self.modules {
            modules.push(read(path, MAX_BYTES).await?);
        }
        let bytes = if let Some(path) = self.wiring {
            let wiring = read(&path, MAX_BYTES).await?;
            assemble(&wiring, &modules)
        } else {
            identity(&modules[0]).and_then(|id| serde_json::to_vec(&id).map_err(|e| e.to_string()))
        };
        match bytes {
            Ok(data) => {
                // A newline could push an exactly 1 MiB graph past the reader limit.
                std::io::stdout().lock().write_all(&data)?;
                Ok(0)
            }
            Err(error) => {
                eprintln!("parallax: {error}");
                Ok(2)
            }
        }
    }
}
