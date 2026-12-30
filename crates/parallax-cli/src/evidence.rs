mod reviewed;
use std::path::PathBuf;

use anyhow::Result;
use clap::{ArgGroup, Args};
use parallax_engine::verify::evidence::{audit, Audit};

use crate::{read, Format, MAX_BYTES};

#[derive(Args)]
#[command(group(ArgGroup::new("inputs").required(true).args(["model","base","contract","graph"])))]
#[command(group(ArgGroup::new("composition").args(["contract","graph"])))]
pub(super) struct ReplayEvidence {
    /// Original approved requirements for verify or compare.
    #[arg(
        long,
        required_unless_present_any = ["contract","graph"],
        conflicts_with_all = ["contract","graph"]
    )]
    spec: Option<PathBuf>,
    /// Model used with verify or induct.
    #[arg(long)]
    model: Option<PathBuf>,
    /// Original state and invariant description used with induct.
    #[arg(long, requires = "model", conflicts_with_all = [
        "base", "candidate", "composition", "approval_record",
        "approval_policy", "approval_signature"
    ])]
    system: Option<PathBuf>,
    /// Trusted system used with a reviewed induction. Also supply --baseline-spec.
    #[arg(long, requires_all=["system","baseline_spec"])]
    baseline_system: Option<PathBuf>,
    /// Baseline and candidate Rust files used with compare.
    #[arg(long, requires = "candidate")]
    base: Option<PathBuf>,
    #[arg(long, requires = "base", conflicts_with_all = ["model", "composition"])]
    candidate: Option<PathBuf>,
    /// Single-call contract and its two models from compose.
    #[arg(long, requires_all=["callee","caller"])]
    contract: Option<PathBuf>,
    #[arg(long, requires = "contract", conflicts_with_all = ["model", "base", "graph"])]
    callee: Option<PathBuf>,
    #[arg(long, requires = "contract", conflicts_with_all = ["model", "base", "graph"])]
    caller: Option<PathBuf>,
    /// Typed call graph used with graph.
    #[arg(long)]
    graph: Option<PathBuf>,
    /// Expect graph report v2, validate sharing and rerun each site independently.
    #[arg(long, requires = "graph", conflicts_with_all = ["model", "base", "contract"])]
    share_callees: bool,
    /// Expect refinement of an abstract violation.
    #[arg(long, requires = "composition", conflicts_with_all = ["model", "base"])]
    refine: bool,
    #[command(flatten)]
    review: reviewed::Options,
    /// Saved verify, induct, compare, compose or graph JSON, up to 16 MiB.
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
        if self.system.is_some()
            && self.review.baseline_spec.is_some()
            && self.baseline_system.is_none()
        {
            eprintln!("parallax: state review requires both --baseline-system and --baseline-spec");
            return Ok(2);
        }
        let report = read(&self.report, 16 * MAX_BYTES).await?;
        if let (Some(contract), Some(callee), Some(caller)) =
            (&self.contract, &self.callee, &self.caller)
        {
            let (contract, callee, caller) = tokio::try_join!(
                read(contract, MAX_BYTES),
                read(callee, MAX_BYTES),
                read(caller, MAX_BYTES)
            )?;
            let result = parallax_engine::composition::evidence::audit(
                &report,
                &contract,
                &callee,
                &caller,
                self.timeout_ms,
                self.refine,
            )
            .await;
            self.print_composition(
                &result,
                result.exit_code,
                result.saved_decision.as_deref(),
                &result.stages,
                result.diagnostic.as_deref(),
            )?;
            return Ok(result.exit_code);
        }
        if let Some(path) = &self.graph {
            let graph = read(path, MAX_BYTES).await?;
            use parallax_engine::composition::graph::evidence;
            let result = if self.share_callees {
                evidence::audit_shared(&report, &graph, self.timeout_ms, self.refine).await
            } else {
                evidence::audit(&report, &graph, self.timeout_ms, self.refine).await
            };
            self.print_composition(
                &result,
                result.exit_code,
                result.saved_decision.as_deref(),
                &result.stages,
                result.diagnostic.as_deref(),
            )?;
            return Ok(result.exit_code);
        }
        let spec = read(
            self.spec
                .as_deref()
                .expect("clap requires a specification outside composition"),
            MAX_BYTES,
        )
        .await?;
        if let (Some(old), Some(definition), Some(system), Some(model)) = (
            &self.review.baseline_spec,
            &self.baseline_system,
            &self.system,
            &self.model,
        ) {
            let (system, model) =
                tokio::try_join!(read(system, MAX_BYTES), read(model, MAX_BYTES))?;
            let Some(pair) =
                crate::state::reviewed::prepare(old, definition, &spec, &system).await?
            else {
                return Ok(2);
            };
            return crate::state::reviewed::replay(
                pair,
                &report,
                &spec,
                &model,
                &system,
                self.timeout_ms,
                self.format,
            )
            .await;
        }
        if self.review.requested() {
            return reviewed::run(&self, &report, &spec).await;
        }
        if let (Some(base), Some(candidate)) = (&self.base, &self.candidate) {
            let (base, candidate) =
                tokio::try_join!(read(base, MAX_BYTES), read(candidate, MAX_BYTES))?;
            let result =
                parallax_rust::audit_source(&report, &spec, &base, &candidate, self.timeout_ms)
                    .await;
            match self.format {
                Format::Json => println!("{}", serde_json::to_string_pretty(&result)?),
                Format::Text => {
                    header(result.exit_code, result.saved_decision.as_deref());
                    println!("Source inputs match  {}", result.inputs_match);
                    println!("Source evidence integrity  {}", result.integrity);
                    if let Some(model) = &result.model_audit {
                        display(model);
                    }
                    println!(
                        "Compiler agreement  {} · {} compiled replays",
                        result.compiler_agreement, result.compiled_replays
                    );
                    if let Some(reason) = &result.diagnostic {
                        println!("{reason}");
                    }
                }
            }
            return Ok(result.exit_code);
        }
        let model = read(
            self.model
                .as_deref()
                .expect("clap requires a model or source pair"),
            MAX_BYTES,
        )
        .await?;
        if let Some(path) = &self.system {
            let system = read(path, MAX_BYTES).await?;
            let result = parallax_engine::system::evidence::audit(
                &report,
                &spec,
                &model,
                &system,
                self.timeout_ms,
            )
            .await;
            match self.format {
                Format::Json => println!("{}", serde_json::to_string_pretty(&result)?),
                Format::Text => {
                    header(result.exit_code, result.saved_decision.as_deref());
                    println!("Induction inputs match  {}", result.inputs_match);
                    if let Some(nested) = &result.model_audit {
                        display(nested);
                    } else if let Some(reason) = &result.diagnostic {
                        println!("{reason}");
                    }
                }
            }
            return Ok(result.exit_code);
        }
        let result = audit(&report, &spec, &model, self.timeout_ms).await;
        match self.format {
            Format::Json => println!("{}", serde_json::to_string_pretty(&result)?),
            Format::Text => {
                header(result.exit_code, result.saved_decision.as_deref());
                display(&result);
            }
        }
        Ok(result.exit_code)
    }
    fn print_composition(
        &self,
        result: &impl serde::Serialize,
        code: u8,
        decision: Option<&str>,
        stages: &[parallax_engine::composition::evidence::Stage],
        diagnostic: Option<&str>,
    ) -> Result<()> {
        match self.format {
            Format::Json => println!("{}", serde_json::to_string_pretty(result)?),
            Format::Text => {
                header(code, decision);
                for stage in stages {
                    println!(
                        "Stage  {} · saved decision {}",
                        stage.name,
                        stage
                            .audit
                            .saved_decision
                            .as_deref()
                            .unwrap_or("unavailable")
                    );
                    display(&stage.audit);
                }
                if let Some(reason) = diagnostic {
                    println!("{reason}");
                }
            }
        }
        Ok(())
    }
}

fn header(exit_code: u8, saved_decision: Option<&str>) {
    let status = match exit_code {
        0 => "consistent",
        2 => "invalid or inconclusive",
        _ => "error",
    };
    println!("Evidence replay · {status} (exit {exit_code}) · no release authority");
    println!(
        "Saved decision  {}",
        saved_decision.unwrap_or("unavailable")
    );
}

fn display(result: &Audit) {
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
