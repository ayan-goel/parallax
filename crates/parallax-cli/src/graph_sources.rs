//! Bind one explicit source inventory to fresh site and caller checks.
mod replay;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use anyhow::Result;
use clap::Args;
use parallax_engine::{
    composition::graph::{self, interface, GraphReport},
    policy::Outcome,
};
use parallax_rust::{calls::inspect_calls, helper};
use serde::Serialize;
use serde_json::Value;

use crate::{read, revisions::sources as committed, MAX_BYTES};

#[derive(Args)]
pub(super) struct GraphSources {
    #[command(flatten)]
    pub(crate) revisions: committed::Selection,
    /// Reviewed graph with one direct return binding.
    #[arg(long)]
    pub(crate) graph: PathBuf,
    /// Straight-line Rust caller. Inspected without execution.
    #[arg(long)]
    pub(crate) caller: PathBuf,
    /// Supply exactly one restricted Rust function per distinct graph contract ID.
    #[arg(long, required = true, value_name = "ID=PATH")]
    pub(crate) helper: Vec<String>,
    /// Replay a complete saved diagnostic using the same inputs and budget.
    #[arg(long)]
    pub(crate) audit: Option<PathBuf>,
    /// Budget per solver query, for the graph and each helper.
    #[arg(long, default_value_t = 5000)]
    pub(crate) timeout_ms: u64,
}

type Sources = BTreeMap<String, (Vec<String>, Vec<u8>)>;

pub(crate) struct Inputs {
    pub(crate) graph: Vec<u8>,
    pub(crate) caller: Vec<u8>,
    pub(crate) sources: Sources,
    pub(crate) git: Option<Value>,
}

pub(crate) struct Selection {
    pub(crate) path: PathBuf,
    pub(crate) sites: Vec<String>,
}

#[derive(Serialize)]
struct HelperReport {
    sites: Vec<String>,
    check: helper::Check,
}

#[derive(Serialize)]
struct Report {
    version: u32,
    target: &'static str,
    release_authority: bool,
    caller_executed: bool,
    timeout_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    git: Option<Value>,
    caller: Value,
    graph: GraphReport,
    helpers: BTreeMap<String, HelperReport>,
    conflicts: BTreeSet<String>,
    exit_code: u8,
}

impl GraphSources {
    pub(crate) fn select(&self, bytes: &[u8]) -> Result<BTreeMap<String, Selection>, String> {
        let wiring = interface::wiring(bytes)?;
        let mut sources = BTreeMap::new();
        // Never infer file paths from graph names. Require a bijection before
        // reading any helper so duplicate IDs cannot replace an earlier file.
        for entry in &self.helper {
            let (id, path) = entry
                .split_once('=')
                .filter(|(_, path)| !path.is_empty())
                .ok_or("expected --helper ID=PATH")?;
            if !wiring.contracts.contains_key(id) || sources.contains_key(id) {
                return Err(format!("unknown or duplicate helper {id:?}"));
            }
            sources.insert(
                id.to_owned(),
                Selection {
                    path: path.into(),
                    sites: vec![],
                },
            );
        }
        for (name, site) in wiring.calls {
            let selection = sources
                .get_mut(&site.contract)
                .ok_or_else(|| format!("missing helper {:?}", site.contract))?;
            selection.sites.push(name);
        }
        Ok(sources)
    }

    async fn local(&self) -> Result<Option<Inputs>> {
        let bytes = read(&self.graph, MAX_BYTES).await?;
        let selected = match self.select(&bytes) {
            Ok(selected) => selected,
            Err(reason) => {
                eprintln!("parallax: {reason}");
                return Ok(None);
            }
        };
        let caller = read(&self.caller, MAX_BYTES).await?;
        let mut sources = BTreeMap::new();
        for (id, entry) in selected {
            sources.insert(id, (entry.sites, read(&entry.path, MAX_BYTES).await?));
        }
        Ok(Some(Inputs {
            graph: bytes,
            caller,
            sources,
            git: None,
        }))
    }

    pub async fn run(self) -> Result<u8> {
        let inputs = if self.revisions.requested() {
            match self.revisions.load(&self).await {
                Ok(inputs) => inputs,
                Err((code, reason)) => {
                    eprintln!("parallax: {reason}");
                    return Ok(code);
                }
            }
        } else {
            let Some(files) = self.local().await? else {
                return Ok(2);
            };
            files
        };
        let inspection = inspect_calls(&inputs.graph, &inputs.caller);
        if let Some(path) = self.audit {
            let saved = read(&path, 16 * MAX_BYTES).await?;
            let result = replay::audit(&saved, &inputs, &inspection, self.timeout_ms).await;
            println!("{}", self.revisions.render(&result)?);
            return Ok(result.exit_code);
        }
        let report = match self.verify_inputs(inputs, inspection).await {
            Ok(report) => report,
            Err(reason) => {
                eprintln!("parallax: {reason}");
                return Ok(2);
            }
        };
        println!("{}", self.revisions.render(&report)?);
        Ok(report.exit_code)
    }

    // The repository path shares exactly the standalone selection, verification
    // and audit logic. It cannot fall back to local files or a saved selection.
    pub(crate) async fn repository_check(
        &self,
        saved: Option<&[u8]>,
    ) -> Result<(u8, Value), (u8, String)> {
        let inputs = self.revisions.load(self).await?;
        let inspection = inspect_calls(&inputs.graph, &inputs.caller);
        if let Some(bytes) = saved {
            let result = replay::audit(bytes, &inputs, &inspection, self.timeout_ms).await;
            return Ok((result.exit_code, serde_json::json!(result)));
        }
        let result = self
            .verify_inputs(inputs, inspection)
            .await
            .map_err(|e| (2, e))?;
        Ok((result.exit_code, serde_json::json!(result)))
    }

    async fn verify_inputs(&self, inputs: Inputs, inspection: Value) -> Result<Report, String> {
        let Inputs {
            graph: bytes,
            sources,
            git,
            ..
        } = inputs;
        // Check all modeled sites afresh even for a caller mismatch. Refinement
        // preserves an abstract failure and its exact follow-up separately.
        let graph = graph::check(&bytes, self.timeout_ms, None, true).await?;
        let mut helpers = BTreeMap::new();
        for (id, (sites, source)) in sources {
            // Graph validation makes a contract ID unique to one typed body.
            // The universal correspondence is independent of actual arguments.
            let check = helper::check(&bytes, &sites[0], &source, self.timeout_ms).await;
            helpers.insert(id, HelperReport { sites, check });
        }
        let sites = graph.calls.iter().map(|c| &c.callee);
        let definitions = helpers.values().filter_map(|h| h.check.report.as_ref());
        let conflicts = contradictions(sites.chain(definitions).filter_map(|r| {
            r.results
                .first()
                .map(|f| (f.requirement.id.as_str(), f.outcome))
        }));
        let code = combined_exit(
            graph.exit_code,
            inspection["matches"] == true,
            !conflicts.is_empty(),
            helpers.values().map(|h| h.check.exit_code),
        );
        let report = Report {
            version: if git.is_some() { 2 } else { 1 },
            git,
            target: "rust_graph_sources",
            release_authority: false,
            caller_executed: false,
            timeout_ms: self.timeout_ms,
            caller: inspection,
            graph,
            helpers,
            conflicts,
            exit_code: code,
        };
        Ok(report)
    }
}

fn contradictions<'a>(claims: impl Iterator<Item = (&'a str, Outcome)>) -> BTreeSet<String> {
    // Each site's first claim repeats the same implementation obligation as
    // its helper. An inconclusive attempt cannot erase a prior disagreement.
    let mut definitive = BTreeMap::new();
    let mut conflicts = BTreeSet::new();
    for (id, outcome) in claims {
        if matches!(outcome, Outcome::Proven | Outcome::Refuted)
            && definitive
                .insert(id, outcome)
                .is_some_and(|prior| prior != outcome)
        {
            conflicts.insert(id.to_owned());
        }
    }
    conflicts
}

fn combined_exit(
    graph: u8,
    matches: bool,
    conflict: bool,
    helpers: impl Iterator<Item = u8>,
) -> u8 {
    // Follow the engine's priority without granting release authority.
    // An unsupported function must never mask another confirmed discrepancy.
    if conflict {
        return 3;
    }
    let mut code = if matches { 0 } else { 2 };
    for stage in std::iter::once(graph).chain(helpers) {
        match stage {
            0 => (),
            1 => code = 1,
            2 if code != 1 => code = 2,
            2 => (),
            _ => return 3,
        }
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contradictory_implementation_evidence_takes_priority_over_a_failure() {
        use Outcome::*;
        let evidence = [
            ("A", Proven),
            ("B", Refuted),
            ("A", Unknown),
            ("B", Refuted),
            ("A", Refuted),
        ];
        for claims in [
            evidence.into_iter().collect::<Vec<_>>(),
            evidence.into_iter().rev().collect(),
        ] {
            let conflicts = contradictions(claims.into_iter());
            assert_eq!(conflicts, BTreeSet::from(["A".to_owned()]));
            assert_eq!(
                combined_exit(1, true, !conflicts.is_empty(), [0, 2].into_iter()),
                3
            );
        }
        assert_eq!(combined_exit(1, true, false, [0, 2].into_iter()), 1);
        assert_eq!(combined_exit(0, false, false, [1, 3].into_iter()), 3);
    }
}
