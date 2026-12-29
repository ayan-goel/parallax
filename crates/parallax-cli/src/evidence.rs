use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use parallax_engine::verify::evidence::{audit, Audit};

use crate::{read, Files, Format, MAX_BYTES};

#[derive(Args)]
pub(super) struct ReplayEvidence {
    #[command(flatten)]
    files: Files,
    /// Model-only JSON from verify --format json (v1 or v2, up to 16 MiB).
    #[arg(long)]
    report: PathBuf,
    /// Expected original time budget per solver query, also used for replay.
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}

impl ReplayEvidence {
    pub async fn run(self) -> Result<u8> {
        let ((spec, model), report) =
            tokio::try_join!(self.files.read(), read(&self.report, 16 * MAX_BYTES))?;
        let result = audit(&report, &spec, &model, self.timeout_ms).await;
        match self.format {
            Format::Json => println!("{}", serde_json::to_string_pretty(&result)?),
            Format::Text => display(&result),
        }
        Ok(result.exit_code)
    }
}

fn display(result: &Audit) {
    let status = match result.exit_code {
        0 => "consistent",
        2 => "invalid or inconclusive",
        _ => "error",
    };
    println!(
        "Evidence replay · {status} (exit {}) · no release authority",
        result.exit_code
    );
    println!(
        "Saved decision  {}",
        result.saved_decision.as_deref().unwrap_or("unavailable")
    );
    println!("Spec digest matches  {}", result.spec_matches);
    println!("Model digest matches  {}", result.model_matches);
    println!("Evidence integrity  {}", result.integrity);
    println!("Assignments and witnesses  {}", result.witnesses);
    println!(
        "Solver agreement  {} · {} queries replayed",
        result.solver_agreement, result.queries_replayed
    );
    println!("Independent certificate check  {}", result.certificate);
    if let Some(reason) = &result.diagnostic {
        println!("{reason}");
    }
}
