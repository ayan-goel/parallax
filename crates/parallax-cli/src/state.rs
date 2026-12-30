pub(crate) mod reviewed;
use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use parallax_engine::{
    system::{induct, induct_cached},
    verify::CacheOptions,
};

use crate::{read, Files, Format, MAX_BYTES};

#[derive(Args)]
pub(super) struct Induct {
    #[command(flatten)]
    files: Files,
    /// Reviewed state fields, event inputs and invariant.
    #[arg(long)]
    system: PathBuf,
    /// Require an unchanged, independently reviewed policy before induction.
    #[arg(long, requires = "baseline_system")]
    baseline_spec: Option<PathBuf>,
    /// Original state roles and invariant. Requires --baseline-spec.
    #[arg(long, requires = "baseline_spec")]
    baseline_system: Option<PathBuf>,
    /// Private local proof directory. Scope keys to the exact system. Report v2.
    #[arg(long)]
    cache_dir: Option<PathBuf>,
    /// Check every claim afresh in the selected private store.
    #[arg(long, requires = "cache_dir")]
    fresh: bool,
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}

impl Induct {
    pub async fn run(self) -> Result<u8> {
        let ((spec, model), system) =
            tokio::try_join!(self.files.read(), read(&self.system, MAX_BYTES))?;
        // The proposed files are read once. Never open the proof store or
        // run induction for a policy that did not retain approval.
        let review =
            if let (Some(old), Some(definition)) = (&self.baseline_spec, &self.baseline_system) {
                let Some(pair) = reviewed::prepare(old, definition, &spec, &system).await? else {
                    return Ok(2);
                };
                let result = match pair.compare(self.timeout_ms).await {
                    Ok(review) => review,
                    Err(reason) => {
                        eprintln!("parallax: {reason}");
                        return Ok(2);
                    }
                };
                if !result.approval_retained {
                    reviewed::print(&result, None, self.format)?;
                    return Ok(result.exit_code);
                }
                Some(result)
            } else {
                None
            };
        let verification = match self.cache_dir.as_deref() {
            Some(dir) => {
                induct_cached(
                    &spec,
                    &model,
                    &system,
                    self.timeout_ms,
                    CacheOptions {
                        dir,
                        fresh: self.fresh,
                    },
                )
                .await
            }
            None => induct(&spec, &model, &system, self.timeout_ms).await,
        };
        let data = match verification {
            Ok(report) => report,
            Err(e) => {
                eprintln!("parallax: {e}");
                return Ok(2);
            }
        };
        if let Some(review) = review {
            reviewed::print(&review, Some(&data), self.format)?;
            if matches!(self.format, Format::Json) {
                return Ok(data.exit_code);
            }
        }
        match self.format {
            Format::Json => println!("{}", serde_json::to_string_pretty(&data)?),
            Format::Text => {
                println!(
                    "{:?} (exit {}) · model and state invariant",
                    data.report.decision, data.exit_code
                );
                println!("{}", data.report.scope);
                if let Some(cache) = &data.report.cache {
                    println!(
                        "{} reused · {} fresh · {} solver calls",
                        cache.reused, cache.fresh, cache.solver_calls
                    );
                }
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
    /// Replay the full history on this replacement model too. Compare reset and output changes.
    #[arg(long, conflicts_with = "reduce")]
    replacement: Option<PathBuf>,
    /// Remove state-preserving loops before the first failure and replay from reset.
    #[arg(long)]
    reduce: bool,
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
        if let Some(path) = self.replacement {
            let replacement = read(&path, MAX_BYTES).await?;
            let result = tokio::task::spawn_blocking(move || {
                parallax_engine::trace::compare::compare(
                    &spec,
                    &model,
                    &replacement,
                    &system,
                    &history,
                )
            })
            .await?;
            let report = match result {
                Ok(report) => report,
                Err(reason) => {
                    eprintln!("parallax: {reason}");
                    return Ok(2);
                }
            };
            match self.format {
                Format::Json => println!("{}", serde_json::to_string_pretty(&report)?),
                Format::Text => {
                    println!(
                        "Finite comparison · {} · no release authority",
                        report.status
                    );
                    for (label, first) in [
                        ("Original", report.original_failure),
                        ("Replacement", report.replacement_failure),
                    ] {
                        if let Some(i) = first {
                            println!("{label} first failure at event {i} (0 is reset)");
                        }
                    }
                    let mut changes: Vec<_> = report.first_output_changes.iter().collect();
                    changes.sort_by_key(|(_, c)| c.event);
                    for (name, change) in changes {
                        println!(
                            "Event {} · {} · {} → {}",
                            change.event,
                            name,
                            change.before.as_deref().unwrap_or("undefined"),
                            change.after.as_deref().unwrap_or("undefined")
                        );
                    }
                }
            }
            return Ok(report.exit_code);
        }
        if self.reduce {
            let reduced = tokio::task::spawn_blocking(move || {
                parallax_engine::trace::reduce::reduce(&spec, &model, &system, &history)
            })
            .await?;
            let report = match reduced {
                Ok(report) => report,
                Err(reason) => {
                    eprintln!("parallax: {reason}");
                    return Ok(2);
                }
            };
            match self.format {
                Format::Json => println!("{}", serde_json::to_string_pretty(&report)?),
                Format::Text => {
                    println!(
                        "Trace reduction · {} · {} original events · no release authority",
                        report.status, report.original.events_requested
                    );
                    if let (Some(event), Some(history)) = (report.failure_event, &report.history) {
                        println!(
                            "First failure at event {event} · kept {:?}",
                            report.kept_events
                        );
                        if event == 0 {
                            println!("Reset violates the invariant");
                        } else {
                            let failure = &report.original.steps[event - 1];
                            for id in &failure.violated {
                                println!("  {id} violated");
                            }
                            if failure.post_invariant == Some(false) {
                                println!("  Successor violates the invariant");
                            }
                        }
                        println!("History from reset  {history}");
                    } else if report.exit_code == 2 {
                        println!("Incomplete original trace. Inspect JSON for unresolved steps.");
                    } else if report.exit_code == 3 {
                        println!("Replay disagrees with the original trace.");
                    }
                }
            }
            return Ok(report.exit_code);
        }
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
