use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use parallax_engine::trace::search::{search, Search as Report};

use crate::{read, Files, Format, MAX_BYTES};

#[derive(Args)]
pub(super) struct Search {
    #[command(flatten)]
    files: Files,
    /// State fields, event inputs and invariant.
    #[arg(long)]
    system: PathBuf,
    /// Trace file with fixed inputs and 1 to 16 events to try with repetition.
    #[arg(long)]
    alphabet: PathBuf,
    /// Maximum events per history (0 to 16, at most 4096 histories including reset).
    #[arg(long)]
    depth: usize,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}

impl Search {
    pub async fn run(self) -> Result<u8> {
        let ((spec, model), system, alphabet) = tokio::try_join!(
            self.files.read(),
            read(&self.system, MAX_BYTES),
            read(&self.alphabet, MAX_BYTES)
        )?;
        let result = tokio::task::spawn_blocking(move || {
            search(&spec, &model, &system, &alphabet, self.depth)
        })
        .await?;
        let report = match result {
            Ok(report) => report,
            Err(error) => {
                eprintln!("parallax: {error}");
                return Ok(2);
            }
        };
        match self.format {
            Format::Json => println!("{}", serde_json::to_string_pretty(&report)?),
            Format::Text => display(&report)?,
        }
        Ok(report.exit_code)
    }
}

fn display(report: &Report) -> Result<()> {
    println!(
        "Bounded search · {} · depth {} · alphabet {} · {} histories checked",
        report.status, report.depth, report.alphabet_size, report.histories_checked
    );
    println!("Diagnostic only · no release authority");
    if report.status == "exhausted" {
        println!("No violation found within these bounds for the supplied inputs.");
    }
    if let Some(history) = &report.history {
        println!("History from reset  {history}");
    }
    if let Some(trace) = &report.trace {
        println!(
            "Trace · {} required violations · {} unresolved",
            trace.required_violations, trace.unresolved_required
        );
        println!(
            "Reset · invariant {} · state {}",
            serde_json::to_string(&trace.initial_invariant)?,
            serde_json::to_string(&trace.initial_state)?
        );
        for step in &trace.steps {
            println!(
                "Event {} · invariant {} · outputs {}",
                step.index,
                serde_json::to_string(&step.post_invariant)?,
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
    Ok(())
}
