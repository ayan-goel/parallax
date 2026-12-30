//! Compare one restricted Rust function across commits with the base policy.

mod ci;
mod git;

use std::path::PathBuf;

use clap::Args;
use git::{Blob, Failure, Git};
use serde_json::{json, Value};

#[derive(Args)]
pub(super) struct Revisions {
    /// Local Git repository root.
    #[arg(long, default_value = ".")]
    repo: PathBuf,
    /// Trusted base commit ID, HEAD or fully qualified ref.
    #[arg(long)]
    base: String,
    /// Candidate commit ID, HEAD or fully qualified ref.
    #[arg(long)]
    candidate: String,
    /// Approved manifest path at the base commit, relative to the repository root.
    #[arg(long)]
    spec: String,
    /// Repository-relative path of the restricted Rust function.
    #[arg(long)]
    path: String,
    /// Candidate path after a rename. Defaults to the base path.
    #[arg(long)]
    candidate_path: Option<String>,
    /// Wall clock limit per solver query in milliseconds.
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
    /// Wrap the JSON report with a Markdown summary and revision-bound annotations.
    #[arg(long)]
    ci: bool,
}

fn identity(commit: &str, path: &str, blob: &Blob, digest: &str) -> Value {
    json!({"commit":commit,"path":path,"blob":blob.id,"sha256":digest})
}

impl Failure {
    fn at(self, role: &str) -> Self {
        match self {
            Self::Input(reason) => Self::Input(format!("{role}: {reason}")),
            Self::Tool(reason) => Self::Tool(format!("{role}: {reason}")),
        }
    }
}

impl Revisions {
    async fn compare(&self) -> Result<(u8, Value, Option<String>), Failure> {
        let git = Git(&self.repo);
        git.root().await?;
        let base = git.commit(&self.base).await.map_err(|e| e.at("base"))?;
        let candidate = if self.candidate == self.base {
            base.clone()
        } else {
            git.commit(&self.candidate)
                .await
                .map_err(|e| e.at("candidate"))?
        };
        let path = self.candidate_path.as_ref().unwrap_or(&self.path);
        // From here on, use only resolved commit IDs. Never consult a policy
        // supplied by the candidate or the current working tree.
        let spec = git
            .blob(&base, &self.spec)
            .await
            .map_err(|e| e.at("spec"))?;
        let before = git
            .blob(&base, &self.path)
            .await
            .map_err(|e| e.at("base"))?;
        let after = git
            .blob(&candidate, path)
            .await
            .map_err(|e| e.at("candidate"))?;
        let comparison =
            parallax_rust::compare(&spec.bytes, &before.bytes, &after.bytes, self.timeout_ms)
                .await
                .map_err(Failure::Input)?;
        // Early source rejection has no nested model report. Use the
        // same bytes as comparison to describe the protected scope.
        let scope = if self.ci && comparison.report.is_none() {
            serde_json::from_slice::<parallax_engine::ir::Specification>(&spec.bytes)
                .ok()
                .map(|s| s.scope)
        } else {
            None
        };
        Ok((
            comparison.exit_code,
            json!({
                "target":"git_revisions","version":1,"decision":comparison.decision,
                "exit_code":comparison.exit_code,
                "base":identity(&base,&self.path,&before,&comparison.base.sha256),
                "candidate":identity(&candidate,path,&after,&comparison.candidate.sha256),
                "spec":identity(&base,&self.spec,&spec,&comparison.spec_sha256),
                "comparison":comparison,
            }),
            scope,
        ))
    }

    pub async fn run(self) -> anyhow::Result<u8> {
        let (exit, report, scope) = match self.compare().await {
            Ok(result) => result,
            Err(error) => {
                let (exit, decision, diagnostic) = match error {
                    Failure::Input(e) => (2, "incomplete", e),
                    Failure::Tool(e) => (3, "error", e),
                };
                (
                    exit,
                    json!({
                        "target":"git_revisions","version":1,"decision":decision,"exit_code":exit,
                        "diagnostic":diagnostic,"comparison":null,
                        "requested":{"base":self.base,"candidate":self.candidate,"spec":self.spec,
                            "path":self.path,"candidate_path":self.candidate_path.as_ref().unwrap_or(&self.path)}
                    }),
                    None,
                )
            }
        };
        if self.ci {
            println!("{}", ci::render(report, scope.as_deref(), self.timeout_ms)?);
        } else {
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        Ok(exit)
    }
}
