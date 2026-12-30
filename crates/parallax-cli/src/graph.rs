use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use parallax_engine::{
    composition::graph::{check, check_shared, GraphReport},
    policy::Decision,
    verify::CacheOptions,
};

use crate::{compose::stage, read, Format, MAX_BYTES};

#[derive(Args)]
pub(super) struct Graph {
    /// Graph containing the caller, contracts, implementations and call arguments.
    #[arg(long)]
    graph: PathBuf,
    /// Trusted private store for abstract caller proofs. Always recheck each call.
    #[arg(long)]
    cache_dir: Option<PathBuf>,
    /// Force fresh verification even if the cache has a matching proof.
    #[arg(long, requires = "cache_dir")]
    fresh: bool,
    /// Share identical passing implementation proofs within this run. Keep site checks fresh. Report v2.
    #[arg(long, conflicts_with = "fresh")]
    share_callees: bool,
    /// Check an abstract violation against the inlined implementations.
    #[arg(long)]
    refine: bool,
    /// Time budget for each solver query in milliseconds.
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}

impl Graph {
    pub async fn run(self) -> Result<u8> {
        let bytes = read(&self.graph, MAX_BYTES).await?;
        let options = self.cache_dir.as_deref().map(|dir| CacheOptions {
            dir,
            fresh: self.fresh,
        });
        let result = if self.share_callees {
            check_shared(&bytes, self.timeout_ms, options, self.refine).await
        } else {
            check(&bytes, self.timeout_ms, options, self.refine).await
        };
        let report = match result {
            Ok(report) => report,
            Err(error) => {
                eprintln!("parallax: {error}");
                return Ok(2);
            }
        };
        match self.format {
            Format::Json => println!("{}", serde_json::to_string_pretty(&report)?),
            Format::Text => summary(&report)?,
        }
        Ok(report.exit_code)
    }
}

fn summary(report: &GraphReport) -> Result<()> {
    println!(
        "{:?} (exit {}) · {} modeled calls",
        report.decision,
        report.exit_code,
        report.calls.len()
    );
    for call in &report.calls {
        println!("Call {}", call.name);
        if !call.dependencies.is_empty() {
            println!("  Depends on {}", call.dependencies.join(", "));
        }
        if let Some(origin) = report
            .callee_origins
            .as_ref()
            .and_then(|m| m.get(&call.name))
        {
            println!("  Implementation proof from {origin}");
        }
        stage("Callee", &call.callee)?;
        stage("Call site", &call.precondition)?;
    }
    if let Some(caller) = &report.abstract_caller {
        stage("Abstract caller", caller)?;
        if caller.decision == Decision::Fail && report.concrete_caller.is_none() {
            println!(
                "Concrete reachability is unknown. Use --refine to check the implementations."
            );
        }
    }
    if let Some(caller) = &report.concrete_caller {
        stage("Inlined caller", caller)?;
    }
    for claim in &report.blocked {
        println!("{} · not run · {}", claim.id, claim.reason);
    }
    Ok(())
}

#[derive(Args)]
pub(super) struct Discover {
    /// Original graph v1.
    #[arg(long)]
    before: PathBuf,
    /// Proposed graph v1.
    #[arg(long)]
    after: PathBuf,
    /// Hand-labeled candidate edges and affected sites.
    #[arg(long)]
    expected: Option<PathBuf>,
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
}

impl Discover {
    pub async fn run(self) -> Result<u8> {
        let (before, after) =
            tokio::try_join!(read(&self.before, MAX_BYTES), read(&self.after, MAX_BYTES))?;
        let labels = match self.expected {
            Some(path) => Some(read(&path, MAX_BYTES).await?),
            None => None,
        };
        match parallax_engine::composition::graph::discover::discover(
            &before,
            &after,
            labels.as_deref(),
            self.timeout_ms,
        )
        .await
        {
            Ok(report) => {
                println!("{}", serde_json::to_string_pretty(&report)?);
                Ok(report.exit_code)
            }
            Err(e) => {
                eprintln!("parallax: {e}");
                Ok(2)
            }
        }
    }
}

#[derive(Args)]
pub(super) struct InspectCalls {
    /// Explicit v1 graph with one direct return binding.
    #[arg(long)]
    graph: PathBuf,
    /// One straight-line Rust caller, up to 16 KiB.
    #[arg(long)]
    source: PathBuf,
}

impl InspectCalls {
    pub async fn run(self) -> Result<u8> {
        let (graph, source) =
            tokio::try_join!(read(&self.graph, MAX_BYTES), read(&self.source, MAX_BYTES))?;
        let report = parallax_rust::calls::inspect_calls(&graph, &source);
        println!("{}", serde_json::to_string_pretty(&report)?);
        Ok(serde_json::from_value(report["exit_code"].clone())?)
    }
}

#[derive(Args)]
pub(super) struct CheckHelper {
    /// Reviewed graph containing the expected helper body and contract.
    #[arg(long)]
    graph: PathBuf,
    /// Named graph call site.
    #[arg(long)]
    site: String,
    /// Single restricted Rust function named for the contract. Allows u64 div_ceil or saturating_add as the whole body.
    #[arg(long)]
    source: PathBuf,
    /// Rebuild a saved helper comparison, including the compiled observations.
    #[arg(long)]
    audit: Option<PathBuf>,
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
}

impl CheckHelper {
    pub async fn run(self) -> Result<u8> {
        let (graph, source) =
            tokio::try_join!(read(&self.graph, MAX_BYTES), read(&self.source, MAX_BYTES))?;
        if let Some(path) = self.audit {
            let saved = read(&path, 16 * MAX_BYTES).await?;
            let audit = parallax_rust::helper::evidence::audit(
                &saved,
                &graph,
                &self.site,
                &source,
                self.timeout_ms,
            )
            .await;
            println!("{}", serde_json::to_string_pretty(&audit)?);
            return Ok(audit.exit_code);
        }
        let report =
            parallax_rust::helper::check(&graph, &self.site, &source, self.timeout_ms).await;
        println!("{}", serde_json::to_string_pretty(&report)?);
        Ok(report.exit_code)
    }
}
