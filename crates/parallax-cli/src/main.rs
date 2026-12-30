use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

use anyhow::{ensure, Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use parallax_engine::eval::evaluate;
use tokio::io::AsyncReadExt;

mod agents;
mod assemble;
mod check;
mod compose;
mod display;
mod evidence;
mod fallible;
mod graph;
mod graph_sources;
mod history;
mod impact;
mod module_check;
mod review;
mod revisions;
mod search;
mod signature;
mod source;
mod state;

const MAX_BYTES: u64 = 1024 * 1024;

#[derive(Parser)]
#[command(name = "parallax", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Args)]
struct Files {
    /// Version 1 requirement manifest.
    #[arg(long)]
    spec: PathBuf,
    /// Version 1 calculation with the declared outputs.
    #[arg(long)]
    model: PathBuf,
}

impl Files {
    async fn read(&self) -> Result<(Vec<u8>, Vec<u8>)> {
        tokio::try_join!(read(&self.spec, MAX_BYTES), read(&self.model, MAX_BYTES))
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

#[derive(Subcommand)]
enum Command {
    /// Run all checks listed in the trusted base commit and account for changed Rust files.
    CheckRepo(revisions::repository::CheckRepo),
    /// Draft an unapproved equivalence policy and repository entry for a committed Rust file.
    InitCheck(revisions::repository::starter::InitCheck),
    /// Archive and replay revision-labeled model and source evidence. JSON diagnostic.
    History(history::History),
    /// Compare typed call dependencies and audit predictions with fresh runs. JSON diagnostic.
    Discover(graph::Discover),
    /// Compare committed modules under the base wiring with two fresh graph checks. Diagnostic only.
    DiscoverRevisions(revisions::modules::DiscoverRevisions),
    /// Compare two committed Rust files under the base policy or audit a saved Git check.
    Revisions(revisions::Revisions),
    /// Propose and check a case split or repair against a fresh model result.
    /// Invalid targets or oversized requests exit 2 before login.
    /// File and provider failures retain any original verification in JSON and exit 3.
    Advise(agents::Advise),
    /// Check a Rust edit against compiled violations and every observed input. No files are changed.
    /// Pending approvals keep exit 2 even when all compiled replays agree.
    AdviseRust(agents::rust::AdviseRust),
    /// Emit the exact approval message for an external reviewer to sign.
    ApprovalMessage(signature::ApprovalMessage),
    /// Compute exact identities for independent review. No approval is granted.
    ApprovalIdentity(Files),
    /// Inspect one restricted function offline. JSON diagnostic only.
    InspectRust(agents::Inspect),
    /// Compare straight-line Rust helper calls with typed graph wiring. No compiler or release decision.
    InspectCalls(graph::InspectCalls),
    /// Check a restricted Rust helper against its modeled graph body and contract. Diagnostic only.
    CheckHelper(graph::CheckHelper),
    /// Check a pinned Rust module profile with offline native observations. Diagnostic only.
    CheckModule(module_check::CheckModule),
    /// Compare closed Rust wrappers returning Result and replay compiled samples. Diagnostic only.
    CompareResults(fallible::CompareResults),
    /// Check caller wiring, every selected Rust helper and the full graph. Diagnostic only.
    CheckGraphSources(graph_sources::GraphSources),
    /// Validate a formal draft and preserve a separate critique. No approval.
    Draft(agents::Draft),
    /// Compare two unapproved proposals and their examples locally. Exit 2 on changes or unresolved checks.
    CompareDrafts(agents::comparison::CompareDrafts),
    /// Check case coverage and every original goal. Cross-check samples from both reports. JSON diagnostic only.
    CheckSplit(agents::Split),
    /// Verify a one-binding model repair and check samples against both models. JSON diagnostic only.
    CheckRepair(agents::Repair),
    /// Prove a supplied invariant at reset and across every modeled event.
    Induct(state::Induct),
    /// Simulate a finite history from reset. Completed traces are diagnostic only.
    Trace(state::Trace),
    /// Search bounded event histories from reset for a violation. Diagnostic only.
    Search(search::Search),
    /// Check one call via an approved contract and prove the caller's guarantees.
    Compose(compose::Compose),
    /// Assemble a typed graph from explicit modules and pinned interfaces.
    Assemble(assemble::Assemble),
    /// Verify an acyclic graph of named calls and the caller's guarantees.
    Graph(graph::Graph),
    /// Verify two restricted Rust functions and compile validated replay samples.
    Compare(source::Compare),
    /// Reproduce one input on a restricted Rust pair without Z3.
    Replay(source::Replay),
    /// Audit model, restricted Rust, single-call or graph evidence with fresh checks. Diagnostic only.
    ReplayEvidence(evidence::ReplayEvidence),
    /// Test local Z3 proof and witness handling without model providers.
    Doctor,
    /// Check a typed model with Z3. Exit 0 pass, 1 fail, 2 incomplete, 3 error.
    Verify(check::Verify),
    /// Compare local or committed specifications against an independently trusted baseline.
    ReviewSpec(review::ReviewSpec),
    /// Explain affected claims using two fresh runs. Diagnostic only.
    Impact(impact::Impact),
    /// Evaluate one model input locally. Success means evaluation ran, even for a violation.
    Evaluate {
        #[command(flatten)]
        files: Files,
        /// JSON object mapping every input name to a decimal or Boolean string.
        #[arg(long)]
        inputs: String,
    },
    /// Review a rule through signed-in Codex (uses ChatGPT) or an existing session.
    Review(agents::Review),
}

#[tokio::main]
async fn main() -> ExitCode {
    match run(Cli::parse().command).await {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("parallax: {error:#}");
            ExitCode::from(3)
        }
    }
}

async fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let file = tokio::fs::File::open(path)
        .await
        .with_context(|| path.display().to_string())?;
    // Read one extra byte to reject oversized files without ever accepting a
    // truncated manifest or sending a partial requirement for review.
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).await?;
    ensure!(
        bytes.len() as u64 <= limit,
        "{} exceeds {limit} bytes",
        path.display()
    );
    Ok(bytes)
}

async fn run(command: Command) -> Result<u8> {
    match command {
        Command::History(args) => return args.run().await,
        Command::Discover(args) => return args.run().await,
        Command::DiscoverRevisions(args) => return args.run().await,
        Command::CheckRepo(args) => return args.run().await,
        Command::InitCheck(args) => return args.run().await,
        Command::Revisions(args) => return args.run().await,
        Command::Advise(args) => return args.run().await,
        Command::AdviseRust(args) => return args.run().await,
        Command::ApprovalMessage(args) => return args.run().await,
        Command::ApprovalIdentity(files) => {
            let (spec, model) = files.read().await?;
            match parallax_engine::approval::identity(&spec, &model) {
                Ok(ids) => println!("{}", serde_json::to_string_pretty(&ids)?),
                Err(e) => {
                    eprintln!("parallax: {e}");
                    return Ok(2);
                }
            }
        }
        Command::InspectRust(args) => return args.run().await,
        Command::InspectCalls(args) => return args.run().await,
        Command::CheckHelper(args) => return args.run().await,
        Command::CheckModule(args) => return args.run().await,
        Command::CompareResults(args) => return args.run().await,
        Command::CheckGraphSources(args) => return args.run().await,
        Command::Draft(args) => return args.run().await,
        Command::CompareDrafts(args) => return args.run().await,
        Command::CheckSplit(args) => return args.run().await,
        Command::CheckRepair(args) => return args.run().await,
        Command::Induct(args) => return args.run().await,
        Command::Trace(args) => return args.run().await,
        Command::Search(args) => return args.run().await,
        Command::Compose(args) => return args.run().await,
        Command::Assemble(args) => return args.run().await,
        Command::Graph(args) => return args.run().await,
        Command::Compare(args) => return args.run().await,
        Command::Replay(args) => return args.run().await,
        Command::ReplayEvidence(args) => return args.run().await,
        Command::Impact(args) => return args.run().await,
        Command::Doctor => {
            let version = parallax_engine::check_solver()
                .await
                .map_err(anyhow::Error::msg)?;
            println!("{version}\nProof and witness checks passed.");
        }
        Command::Verify(args) => return args.run().await,
        Command::ReviewSpec(args) => return args.run().await,
        Command::Evaluate { files, inputs } => {
            let (spec, model) = files.read().await?;
            let point = evaluate(
                &serde_json::from_slice(&spec).context("invalid specification")?,
                &serde_json::from_slice(&model).context("invalid model")?,
                &serde_json::from_str(&inputs).context("invalid inputs")?,
            )
            .map_err(anyhow::Error::msg)?;
            println!("{}", serde_json::to_string_pretty(&point)?);
        }
        Command::Review(args) => return args.run().await,
    }
    Ok(0)
}
