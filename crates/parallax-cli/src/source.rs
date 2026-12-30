use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use parallax_rust::Comparison;

use crate::{display::quote, read, review, Format, MAX_BYTES};

#[derive(Args)]
pub(super) struct Pair {
    #[arg(long)]
    spec: PathBuf,
    /// Original restricted Rust function.
    #[arg(long)]
    base: PathBuf,
    /// Proposed restricted Rust function.
    #[arg(long)]
    candidate: PathBuf,
}

impl Pair {
    pub(super) async fn read(&self) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
        tokio::try_join!(
            read(&self.spec, MAX_BYTES),
            read(&self.base, MAX_BYTES),
            read(&self.candidate, MAX_BYTES)
        )
    }
}

#[derive(Args)]
pub(super) struct Replay {
    #[command(flatten)]
    pair: Pair,
    /// JSON map of input names to decimal or Boolean strings.
    #[arg(long)]
    inputs: String,
}

impl Replay {
    pub async fn run(self) -> Result<u8> {
        let (spec, base, candidate) = self.pair.read().await?;
        let point = parallax_rust::replay(
            &spec,
            &base,
            &candidate,
            &serde_json::from_str(&self.inputs)?,
        )
        .await
        .map_err(anyhow::Error::msg)?;
        println!("{}", serde_json::to_string_pretty(&point)?);
        Ok(0)
    }
}

#[derive(Args)]
pub(super) struct Compare {
    #[command(flatten)]
    pair: Pair,
    #[arg(long)]
    baseline_spec: Option<PathBuf>,
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}

impl Compare {
    pub async fn run(self) -> Result<u8> {
        let (spec, base, candidate) = self.pair.read().await?;
        let mut approval = None;
        if let Some(path) = &self.baseline_spec {
            let Some(report) = review::check(path, &spec, self.timeout_ms).await? else {
                return Ok(2);
            };
            if matches!(self.format, Format::Text) {
                review::summary(&report)?;
            }
            if report.exit_code != 0 {
                if matches!(self.format, Format::Json) {
                    println!("{}", serde_json::to_string_pretty(&report)?);
                }
                return Ok(report.exit_code);
            }
            approval = Some(report);
        }
        let report = match parallax_rust::compare(&spec, &base, &candidate, self.timeout_ms).await {
            Ok(value) => value,
            Err(e) => {
                eprintln!("parallax: {e}");
                return Ok(2);
            }
        };
        match self.format {
            Format::Text => self.summary(&report)?,
            Format::Json => {
                let mut data = serde_json::to_value(&report)?;
                if let Some(record) = approval {
                    data["review"] = serde_json::to_value(record)?;
                }
                println!("{}", serde_json::to_string_pretty(&data)?);
            }
        }
        Ok(report.exit_code)
    }

    fn summary(&self, report: &Comparison) -> Result<()> {
        println!(
            "{:?} (exit {}) · restricted Rust · {} compiled replays",
            report.decision,
            report.exit_code,
            report.replays.len()
        );
        if let Some(reason) = &report.diagnostic {
            println!("{reason}");
        }
        for result in &report.results {
            println!(
                "{} r{} · {:?} · {} · {}",
                result.id,
                result.revision,
                result.outcome,
                if result.required {
                    "required"
                } else {
                    "advisory"
                },
                if result.approved { "approved" } else { "draft" }
            );
            if let Some(reason) = &result.reason {
                println!("  {reason}");
            }
            for point in report
                .replays
                .iter()
                .filter(|p| p.id == result.id && p.purpose == "violation")
            {
                println!(
                    "  Compiled baseline {} → candidate {}",
                    point.observed[0], point.observed[1]
                );
                println!(
                    "  parallax replay --spec {} --base {} --candidate {} --inputs '{}'",
                    quote(&self.pair.spec),
                    quote(&self.pair.base),
                    quote(&self.pair.candidate),
                    serde_json::to_string(&point.inputs)?
                );
            }
        }
        if let Some(model) = &report.report {
            println!("Scope  {}", model.scope);
        }
        if let Some(compiler) = &report.compiler {
            println!("{}", compiler.version.lines().next().unwrap_or_default());
        }
        Ok(())
    }
}
