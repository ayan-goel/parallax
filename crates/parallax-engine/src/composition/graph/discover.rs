//! Predict impact over typed call sites. Never skip a solver query on the
//! strength of the prediction, even when the labels and both runs agree.

use super::{check, encode, input::Graph, CallReport, GraphReport};
use crate::policy::Decision;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

type Names = BTreeSet<String>;
type Edges = BTreeSet<[String; 2]>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Labels {
    version: u32,
    edges: Edges,
    affected: Names,
}

#[derive(Serialize)]
pub struct Discovery {
    version: u32,
    target: &'static str,
    release_authority: bool,
    pub exit_code: u8,
    full_check_required: bool,
    diagnostics: Vec<String>,
    edges: Edges,
    added_edges: Edges,
    removed_edges: Edges,
    removed_calls: Names,
    direct_changes: Names,
    affected: Names,
    missing_edges: Edges,
    extra_edges: Edges,
    missing_affected: Names,
    extra_affected: Names,
    labels_supplied: bool,
    validated: Names,
    discrepancies: Names,
    before: Option<GraphReport>,
    after: Option<GraphReport>,
}

#[derive(Default)]
struct Topology {
    domain: Vec<u8>,
    sites: BTreeMap<String, Vec<u8>>,
    edges: Edges,
}

impl Topology {
    fn parse(bytes: &[u8]) -> Result<Self, String> {
        let graph = Graph::parse(bytes)?;
        let mut sites = BTreeMap::new();
        let mut edges = Edges::new();
        for call in &graph.calls {
            // The validated topological order places every source before
            // its consumers. Inputs never shadow a call.
            for source in &call.arguments {
                if sites.contains_key(source) {
                    edges.insert([source.clone(), call.name.clone()]);
                }
            }
            // Keep the ordered arguments, even on repeated edges.
            sites.insert(call.name.clone(), encode(call)?);
        }
        Ok(Self {
            domain: encode(&(&graph.scope, &graph.inputs))?,
            sites,
            edges,
        })
    }

    fn downstream(&self, direct: &Names) -> Names {
        let mut affected = direct.clone();
        loop {
            let count = affected.len();
            for [from, to] in &self.edges {
                if affected.contains(from) {
                    affected.insert(to.clone());
                }
            }
            if count == affected.len() {
                return affected;
            }
        }
    }
}

fn passed(site: &CallReport) -> bool {
    site.callee.decision == Decision::Pass && site.precondition.decision == Decision::Pass
}

fn comparable(site: &CallReport, previous: &CallReport) -> bool {
    [
        (&site.callee, &previous.callee),
        (&site.precondition, &previous.precondition),
    ]
    .iter()
    .all(|(fresh, old)| {
        fresh.solver_version == old.solver_version
            && fresh.timeout_ms == old.timeout_ms
            && fresh.results.len() == old.results.len()
            && fresh.results.iter().zip(&old.results).all(|(a, b)| {
                a.requirement.id == b.requirement.id
                    && a.requirement.revision == b.requirement.revision
                    && a.outcome == b.outcome
            })
    })
}

/// Compare direct edges and their affected closure against optional hand
/// labels, then challenge all predicted unchanged sites with fresh results.
pub async fn discover(
    before: &[u8],
    after: &[u8],
    expected: Option<&[u8]>,
    timeout_ms: u64,
) -> Result<Discovery, String> {
    let labels = expected
        .map(serde_json::from_slice::<Labels>)
        .transpose()
        .map_err(|e| format!("invalid labels: {e}"))?;
    if labels.as_ref().is_some_and(|l| l.version != 1) {
        return Err("expected edge labels v1".into());
    }
    let mut diagnostics = Vec::new();
    let old = Topology::parse(before).unwrap_or_else(|e| {
        diagnostics.push(format!("base: {e}"));
        Topology::default()
    });
    let new = Topology::parse(after).unwrap_or_else(|e| {
        diagnostics.push(format!("candidate: {e}"));
        Topology::default()
    });
    let direct_changes: Names = new
        .sites
        .iter()
        .filter(|(name, signature)| {
            old.domain != new.domain || old.sites.get(*name) != Some(*signature)
        })
        .map(|(name, _)| name.clone())
        .collect();
    let affected = new.downstream(&direct_changes);
    let mut missing_edges = Edges::new();
    let mut extra_edges = Edges::new();
    let mut missing_affected = Names::new();
    let mut extra_affected = Names::new();
    if let Some(l) = &labels {
        missing_edges = &l.edges - &new.edges;
        extra_edges = &new.edges - &l.edges;
        missing_affected = &l.affected - &affected;
        extra_affected = &affected - &l.affected;
        if !(missing_edges.is_empty()
            && extra_edges.is_empty()
            && missing_affected.is_empty()
            && extra_affected.is_empty())
        {
            diagnostics.push("manual labels differ from the inferred graph".into());
        }
    }
    let before = if old.sites.is_empty() {
        None
    } else {
        Some(check(before, timeout_ms, None, true).await?)
    };
    let candidates: BTreeMap<_, _> = before
        .iter()
        .flat_map(|r| &r.calls)
        .filter(|site| {
            diagnostics.is_empty()
                && new.sites.contains_key(&site.name)
                && passed(site)
                && !affected.contains(&site.name)
        })
        .map(|site| (site.name.clone(), site))
        .collect();

    // Caller bindings and claims are never predicted reusable. The joint
    // assumption includes all contracts, even disconnected sites.
    let after = if new.sites.is_empty() {
        None
    } else {
        Some(check(after, timeout_ms, None, true).await?)
    };
    let mut validated = Names::new();
    let mut discrepancies = Names::new();
    for (name, previous) in candidates {
        let current = after
            .as_ref()
            .and_then(|r| r.calls.iter().find(|c| c.name == name));
        match current {
            Some(site) if passed(site) && comparable(site, previous) => {
                validated.insert(name);
            }
            Some(site)
                if site.callee.decision == Decision::Fail
                    || site.precondition.decision == Decision::Fail =>
            {
                discrepancies.insert(name);
            }
            _ => diagnostics.push(format!(
                "{name}: fresh outcome or settings could not validate the prediction"
            )),
        }
    }
    let decisions: Vec<_> = before.iter().chain(&after).map(|r| r.decision).collect();
    let exit_code = if decisions.contains(&Decision::Error) || !discrepancies.is_empty() {
        3
    } else if !diagnostics.is_empty() || decisions.contains(&Decision::Incomplete) {
        2
    } else {
        0
    };
    let removed_calls = old
        .sites
        .keys()
        .filter(|n| !new.sites.contains_key(*n))
        .cloned()
        .collect();
    Ok(Discovery {
        version: 1,
        target: "dependency_discovery",
        release_authority: false,
        exit_code,
        full_check_required: exit_code != 0,
        diagnostics,
        added_edges: &new.edges - &old.edges,
        removed_edges: &old.edges - &new.edges,
        edges: new.edges,
        removed_calls,
        direct_changes,
        affected,
        missing_edges,
        extra_edges,
        missing_affected,
        extra_affected,
        labels_supplied: labels.is_some(),
        validated,
        discrepancies,
        before,
        after,
    })
}
