//! Resolve graph policy and Rust inputs from separate immutable trees.
use super::{ci, identity, Failure, Git};
use crate::graph_sources::{GraphSources, Inputs};
use clap::Args;
use serde_json::json;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Args)]
pub(crate) struct Selection {
    /// Trusted Git commit or ref supplying --graph. Requires --candidate.
    #[arg(long, requires = "candidate")]
    base: Option<String>,
    /// Git commit or ref supplying --caller and all --helper paths. Requires --base.
    #[arg(long, requires = "base")]
    candidate: Option<String>,
    /// Repository root for Git selection. Defaults to the current directory.
    #[arg(long, requires_all=["base","candidate"])]
    repo: Option<PathBuf>,
}

fn relative(path: &Path) -> Result<&str, Failure> {
    path.to_str()
        .ok_or_else(|| Failure::Input("expected a UTF-8 Git path".into()))
}

impl Selection {
    pub(super) fn pinned(repo: PathBuf, base: String, candidate: String) -> Self {
        Self {
            base: Some(base),
            candidate: Some(candidate),
            repo: Some(repo),
        }
    }
    pub(crate) fn requested(&self) -> bool {
        self.base.is_some() || self.candidate.is_some() || self.repo.is_some()
    }

    pub(crate) async fn load(&self, args: &GraphSources) -> Result<Inputs, (u8, String)> {
        self.resolve(args).await.map_err(|error| match error {
            Failure::Input(reason) => (2, ci::literal(&reason)),
            Failure::Tool(reason) => (3, ci::literal(&reason)),
        })
    }

    async fn resolve(&self, args: &GraphSources) -> Result<Inputs, Failure> {
        let (Some(base), Some(candidate)) = (&self.base, &self.candidate) else {
            return Err(Failure::Input("supply both Git revisions".into()));
        };
        let git = Git(self.repo.as_deref().unwrap_or_else(|| Path::new(".")));
        let (policy, revision) = git.pair(base, candidate).await?;
        // INVARIANT: every executable input comes from one pinned proposal.
        // Only the protected base may select the graph's claims and models.
        let path = relative(&args.graph)?;
        let graph = git.blob(&policy, path).await.map_err(|e| e.at("graph"))?;
        let graph_id = identity(&policy, path, &graph);
        let selected = args.select(&graph.bytes).map_err(Failure::Input)?;
        let path = relative(&args.caller)?;
        let caller = git
            .blob(&revision, path)
            .await
            .map_err(|e| e.at("caller"))?;
        let caller_id = identity(&revision, path, &caller);
        let mut ids = BTreeMap::new();
        let mut sources = BTreeMap::new();
        for (contract, entry) in selected {
            let path = relative(&entry.path)?;
            let file = git
                .blob(&revision, path)
                .await
                .map_err(|e| e.at(&contract))?;
            ids.insert(contract.clone(), identity(&revision, path, &file));
            sources.insert(contract, (entry.sites, file.bytes));
        }
        Ok(Inputs {
            graph: graph.bytes,
            caller: caller.bytes,
            sources,
            git: Some(json!({"graph":graph_id,"caller":caller_id,"helpers":ids})),
        })
    }

    pub(crate) fn render(&self, value: &impl serde::Serialize) -> anyhow::Result<String> {
        if self.requested() {
            ci::encode(value)
        } else {
            Ok(serde_json::to_string_pretty(value)?)
        }
    }
}
