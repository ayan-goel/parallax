use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use parallax_engine::system::induct;

use crate::{read, Files, Format, MAX_BYTES};

#[derive(Args)]
pub(super) struct Induct {
    #[command(flatten)]
    files: Files,
    /// Reviewed state fields, event inputs and invariant.
    #[arg(long)]
    system: PathBuf,
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}

impl Induct {
    pub async fn run(self) -> Result<u8> {
        let ((spec, model), system) =
            tokio::try_join!(self.files.read(), read(&self.system, MAX_BYTES))?;
        let data = match induct(&spec, &model, &system, self.timeout_ms).await {
            Ok(report) => report,
            Err(e) => {
                eprintln!("parallax: {e}");
                return Ok(2);
            }
        };
        match self.format {
            Format::Json => println!("{}", serde_json::to_string_pretty(&data)?),
            Format::Text => {
                println!(
                    "{:?} (exit {}) · model and state invariant",
                    data.report.decision, data.exit_code
                );
                println!("{}", data.report.scope);
                if let Some(message) = &data.report.diagnostic {
                    println!("{message}");
                }
                for result in &data.report.results {
                    println!(
                        "{} · {:?} · {}",
                        result.requirement.id, result.outcome, result.requirement.description
                    );
                    if let Some(reason) = &result.reason {
                        println!("  {reason}");
                    }
                    if let Some(point) = &result.witness {
                        println!(
                            "  Single assignment (reachability unchecked)  {} → {}",
                            serde_json::to_string(&point.inputs)?,
                            serde_json::to_string(&point.outputs)?
                        );
                    }
                }
            }
        }
        Ok(data.exit_code)
    }
}

#[derive(Args)]
pub(super) struct Trace {
    #[command(flatten)]
    files: Files,
    #[arg(long)]
    system: PathBuf,
    /// Constant inputs and a finite list of event assignments.
    #[arg(long)]
    history: PathBuf,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}

impl Trace {
    pub async fn run(self) -> Result<u8> {
        let ((spec, model), system, history) = tokio::try_join!(
            self.files.read(),
            read(&self.system, MAX_BYTES),
            read(&self.history, MAX_BYTES)
        )?;
        // Keep bounded but CPU-heavy histories off the I/O worker thread.
        let result = tokio::task::spawn_blocking(move || {
            parallax_engine::trace::trace(&spec, &model, &system, &history)
        })
        .await?;
        let trace = match result {
            Ok(t) => t,
            Err(e) => {
                eprintln!("parallax: {e}");
                return Ok(2);
            }
        };
        match self.format {
            Format::Json => println!("{}", serde_json::to_string_pretty(&trace)?),
            Format::Text => {
                println!(
                    "Finite trace only · {}/{} events · {} required violations · {} unresolved",
                    trace.steps.len(),
                    trace.events_requested,
                    trace.required_violations,
                    trace.unresolved_required
                );
                println!(
                    "Reset  {} · invariant {}",
                    serde_json::to_string(&trace.initial_state)?,
                    serde_json::to_string(&trace.initial_invariant)?
                );
                for step in &trace.steps {
                    println!(
                        "Event {} · invariant {}",
                        step.index,
                        serde_json::to_string(&step.post_invariant)?
                    );
                    println!(
                        "  {} → {}",
                        serde_json::to_string(&step.evaluation.inputs)?,
                        serde_json::to_string(&step.evaluation.outputs)?
                    );
                    for id in &step.violated {
                        println!("  {id} violated");
                    }
                    for id in &step.unresolved {
                        println!("  {id} unresolved");
                    }
                }
                if let Some(reason) = &trace.stopped_reason {
                    println!("Stopped  {reason}");
                }
            }
        }
        Ok(if trace.stopped_reason.is_some() { 2 } else { 0 })
    }
}
