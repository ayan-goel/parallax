use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use parallax_engine::impact::{analyze, ImpactReport};

use crate::{read, Format, MAX_BYTES};

#[derive(Args)]
pub(super) struct Impact {
    /// Approved manifest for the original model.
    #[arg(long)]
    spec: PathBuf,
    /// Optional changed manifest. Defaults to the original.
    #[arg(long)]
    after_spec: Option<PathBuf>,
    #[arg(long)]
    before: PathBuf,
    #[arg(long)]
    after: PathBuf,
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}

impl Impact {
    pub async fn run(self) -> Result<u8> {
        let (spec, before, after) = tokio::try_join!(
            read(&self.spec, MAX_BYTES),
            read(&self.before, MAX_BYTES),
            read(&self.after, MAX_BYTES),
        )?;
        let changed = match self.after_spec {
            Some(path) => Some(read(&path, MAX_BYTES).await?),
            None => None,
        };
        let report = match analyze(
            &spec,
            &before,
            changed.as_deref().unwrap_or(&spec),
            &after,
            self.timeout_ms,
        )
        .await
        {
            Ok(report) => report,
            Err(e) => {
                eprintln!("parallax: {e}");
                return Ok(2);
            }
        };
        match self.format {
            Format::Json => println!("{}", serde_json::to_string_pretty(&report)?),
            Format::Text => summary(&report),
        }
        // The diagnostic describes two completed runs. A confirmed regression
        // is a useful comparison, while a contradicted prediction invalidates it.
        if report.before.exit_code == 3
            || report.after.exit_code == 3
            || report
                .claims
                .iter()
                .any(|c| c.prediction_validated == Some(false))
        {
            return Ok(3);
        }
        Ok(
            if report.before.exit_code == 2 || report.after.exit_code == 2 {
                2
            } else {
                0
            },
        )
    }
}

fn summary(report: &ImpactReport) {
    println!(
        "Impact only · fresh runs · {:?} → {:?} · {} + {} solver calls",
        report.before.decision,
        report.after.decision,
        report.before_solver_calls,
        report.after_solver_calls
    );
    for run in [&report.before, &report.after] {
        if let Some(reason) = &run.diagnostic {
            println!("{reason}");
        }
    }
    for claim in &report.claims {
        println!(
            "{} r{} · {:?} · {:?} · {}",
            claim.id, claim.revision, claim.action, claim.outcome, claim.reason
        );
        if !claim.path.is_empty() {
            println!("  {}", claim.path.join(" → "));
        }
        if claim.prediction_validated == Some(false) {
            println!("  Fresh evidence contradicts the prediction.");
        }
    }
    for removed in &report.removed {
        println!("{removed} · removed");
    }
}
