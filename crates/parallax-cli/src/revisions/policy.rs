//! Compare two committed manifests without applying the proposal to the code.
use std::path::{Path, PathBuf};

use clap::Args;
use parallax_engine::review::{compare, ReviewReport};
use serde::Serialize;
use serde_json::Value;

use super::{ci, identity, Blob, Failure, Git};
use crate::{review, Format};

#[derive(Args)]
pub(crate) struct Selection {
    /// Select a trusted Git revision for --baseline-spec instead of a local file.
    #[arg(long, requires = "candidate")]
    base: Option<String>,
    /// Select a proposed Git revision for --spec. Requires --base.
    #[arg(long, requires = "base")]
    candidate: Option<String>,
    /// Local repository root for committed manifests. Defaults to the current directory.
    #[arg(long,requires_all=["base","candidate"])]
    repo: Option<PathBuf>,
}

#[derive(Serialize)]
struct Review {
    target: &'static str,
    version: u32,
    release_authority: bool,
    exit_code: u8,
    base: Option<Value>,
    candidate: Option<Value>,
    review: Option<ReviewReport>,
    diagnostic: Option<String>,
}

impl Selection {
    pub(crate) fn requested(&self) -> bool {
        self.base.is_some() || self.candidate.is_some() || self.repo.is_some()
    }

    pub(crate) async fn run(
        &self,
        baseline: &Path,
        proposal: &Path,
        timeout: u64,
        format: Format,
    ) -> anyhow::Result<u8> {
        let mut result = Review {
            target: "git_spec_review",
            version: 1,
            release_authority: false,
            exit_code: 2,
            base: None,
            candidate: None,
            review: None,
            diagnostic: None,
        };
        match self.compare(&mut result, baseline, proposal, timeout).await {
            Ok(report) => {
                result.exit_code = report.exit_code;
                result.review = Some(report);
            }
            Err(Failure::Input(reason)) => result.diagnostic = Some(reason),
            Err(Failure::Tool(reason)) => {
                result.exit_code = 3;
                result.diagnostic = Some(reason);
            }
        }
        match format {
            Format::Json => println!("{}", ci::encode(&result)?),
            Format::Text => {
                if let Some(report) = &result.review {
                    review::summary(report)?;
                } else if let Some(reason) = &result.diagnostic {
                    println!(
                        "Policy review unavailable · exit {} · {}",
                        result.exit_code,
                        ci::literal(reason)
                    );
                }
                for (label, identity) in [("Base", &result.base), ("Candidate", &result.candidate)]
                {
                    if let Some(file) = identity {
                        println!(
                            "{label}  {}  {}",
                            file["commit"],
                            ci::literal(file["path"].as_str().unwrap_or_default())
                        );
                    }
                }
            }
        }
        Ok(result.exit_code)
    }

    async fn compare(
        &self,
        result: &mut Review,
        baseline: &Path,
        proposal: &Path,
        timeout: u64,
    ) -> Result<ReviewReport, Failure> {
        let (old, new) = self.resolve(result, baseline, proposal).await?;
        compare(&old.bytes, &new.bytes, timeout)
            .await
            .map_err(Failure::Input)
    }

    async fn resolve(
        &self,
        result: &mut Review,
        baseline: &Path,
        proposal: &Path,
    ) -> Result<(Blob, Blob), Failure> {
        let (Some(base), Some(candidate)) = (&self.base, &self.candidate) else {
            return Err(Failure::Input("supply both Git revisions".into()));
        };
        let git = Git(self.repo.as_deref().unwrap_or_else(|| Path::new(".")));
        git.root().await?;
        let first = git.commit(base).await.map_err(|e| e.at("base"))?;
        let before = baseline
            .to_str()
            .ok_or_else(|| Failure::Input("expected UTF-8 baseline path".into()))?;
        let old = git
            .blob(&first, before)
            .await
            .map_err(|e| e.at("base policy"))?;
        result.base = Some(identity(&first, before, &old));

        // Resolve an identical ref only once, even if it moves between reads.
        // Neither missing policy may fall back to a working-tree file.
        let second = if base == candidate {
            first
        } else {
            git.commit(candidate).await.map_err(|e| e.at("candidate"))?
        };
        let after = proposal
            .to_str()
            .ok_or_else(|| Failure::Input("expected UTF-8 proposal path".into()))?;
        let new = git
            .blob(&second, after)
            .await
            .map_err(|e| e.at("candidate policy"))?;
        result.candidate = Some(identity(&second, after, &new));
        Ok((old, new))
    }
}
