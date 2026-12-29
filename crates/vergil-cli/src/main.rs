use std::{path::PathBuf, process::ExitCode};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "vergil", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Test local Z3 proof and witness handling without model providers.
    Doctor,
    /// Send a rule to the signed-in Codex CLI for draft feedback. Consumes ChatGPT usage.
    Review { rule: PathBuf },
}

#[tokio::main]
async fn main() -> ExitCode {
    match run(Cli::parse().command).await {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("vergil: {error:#}");
            ExitCode::from(3)
        }
    }
}

async fn run(command: Command) -> Result<u8> {
    match command {
        Command::Doctor => {
            let version = vergil_engine::check_solver()
                .await
                .map_err(anyhow::Error::msg)?;
            println!("{version}\nProof and witness checks passed.");
        }
        Command::Review { rule } => {
            let text =
                std::fs::read_to_string(&rule).with_context(|| rule.display().to_string())?;
            let review = vergil_agents::review(&text).await?;
            println!("{}", serde_json::to_string_pretty(&review)?);
        }
    }
    Ok(0)
}
