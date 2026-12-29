//! Compare validated facts across two fresh runs without serving prior evidence.

mod graph;

pub use graph::{Dependencies, Fact, Graph};
use serde::Serialize;

use crate::{
    ir::Field,
    policy::Outcome,
    verify::{verify, Finding, Report},
};

#[derive(Debug, Serialize)]
pub struct ImpactReport {
    pub version: u32,
    pub before_solver_calls: usize,
    pub after_solver_calls: usize,
    pub claims: Vec<ClaimImpact>,
    pub removed: Vec<String>,
    pub before_facts: Option<Graph>,
    pub after_facts: Option<Graph>,
    pub before: Report,
    pub after: Report,
}

#[derive(Debug, Serialize)]
pub struct ClaimImpact {
    pub id: String,
    pub revision: u32,
    pub action: Action,
    pub reason: String,
    pub path: Vec<String>,
    pub before: Option<Dependencies>,
    pub after: Option<Dependencies>,
    pub outcome: Outcome,
    pub solver_calls: usize,
    /// Only a definitive new verdict validates or contradicts a reuse prediction.
    pub prediction_validated: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Rerun,
    ReuseCandidate,
}

/// Run both manifests in full. The proposed action is a diagnostic only.
/// Counts include attempted solver queries, excluding version probes and zero budgets.
pub async fn analyze(
    old_spec: &[u8],
    old_model: &[u8],
    new_spec: &[u8],
    new_model: &[u8],
    timeout_ms: u64,
) -> Result<ImpactReport, String> {
    let before = verify(old_spec, old_model, timeout_ms)
        .await
        .map_err(|e| format!("before: {e}"))?;
    let after = verify(new_spec, new_model, timeout_ms)
        .await
        .map_err(|e| format!("after: {e}"))?;
    let before_facts = Graph::build(&before, old_spec, old_model)?;
    let after_facts = Graph::build(&after, new_spec, new_model)?;
    let comparison = Comparison {
        before: &before,
        after: &after,
        old: before_facts.as_ref(),
        new: after_facts.as_ref(),
    };
    let claims = after
        .results
        .iter()
        .map(|f| comparison.explain(f))
        .collect();
    let removed = before
        .results
        .iter()
        .filter(|f| find(&after, &f.requirement.id).is_none())
        .map(|f| f.requirement.id.clone())
        .collect();
    Ok(ImpactReport {
        version: 1,
        before_solver_calls: before.results.iter().map(|f| calls(&before, f)).sum(),
        after_solver_calls: after.results.iter().map(|f| calls(&after, f)).sum(),
        claims,
        removed,
        before_facts,
        after_facts,
        before,
        after,
    })
}

fn calls(report: &Report, finding: &Finding) -> usize {
    // The solver adapter records a synthetic unknown without launching Z3 at zero budget.
    if report.timeout_ms == 0 {
        0
    } else {
        finding.queries.len()
    }
}

fn find<'a>(report: &'a Report, id: &str) -> Option<&'a Finding> {
    report.results.iter().find(|f| f.requirement.id == id)
}

fn same_interface(left: &[Field], right: &[Field]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(a, b)| a.name == b.name && a.ty == b.ty)
}

struct Comparison<'a> {
    before: &'a Report,
    after: &'a Report,
    old: Option<&'a Graph>,
    new: Option<&'a Graph>,
}

impl Comparison<'_> {
    fn explain(&self, fresh: &Finding) -> ClaimImpact {
        let id = &fresh.requirement.id;
        let previous = find(self.before, id);
        let (action, reason, path) = match self.invalidation(previous, &fresh.requirement) {
            Some((why, path)) => (Action::Rerun, why, path),
            None => (
                Action::ReuseCandidate,
                "unchanged dependencies and prior proof",
                Vec::new(),
            ),
        };
        // INVARIANT: predictions do not consult the new verdict. Record disagreement
        // separately so a stale prediction cannot hide behind a fresh refutation.
        let prediction_validated = match (action, fresh.outcome) {
            (Action::ReuseCandidate, Outcome::Proven) => Some(true),
            (Action::ReuseCandidate, Outcome::Refuted) => Some(false),
            _ => None,
        };
        ClaimImpact {
            id: id.clone(),
            revision: fresh.requirement.revision,
            action,
            reason: reason.into(),
            path,
            before: previous.and_then(|_| self.old.map(|g| g.dependencies(id))),
            after: self.new.map(|g| g.dependencies(id)),
            outcome: fresh.outcome,
            solver_calls: calls(self.after, fresh),
            prediction_validated,
        }
    }

    fn invalidation(
        &self,
        previous: Option<&Finding>,
        current: &crate::ir::Requirement,
    ) -> Option<(&'static str, Vec<String>)> {
        let changed = |reason, field: &str| Some((reason, vec![field.to_owned()]));
        let (Some(old), Some(new)) = (self.old, self.new) else {
            return changed("validation or solver preflight failed", "diagnostic");
        };
        let Some(previous) = previous else {
            return changed("new requirement", "requirements");
        };
        let prior = &previous.requirement;
        if self.before.scope != self.after.scope {
            return changed("scope changed", "scope");
        }
        // Even an unreferenced input changes the quantified domain and witness shape.
        if !same_interface(&self.before.inputs, &self.after.inputs) {
            return changed("input domain changed", "inputs");
        }
        if !same_interface(&self.before.outputs, &self.after.outputs) {
            return changed("output interface changed", "outputs");
        }
        if let Some(path) = new.first_change(old, &current.id) {
            return Some(("dependency changed", path));
        }
        if prior.revision != current.revision {
            return changed("revision changed", "revision");
        }
        if prior.description != current.description {
            return changed("description changed", "description");
        }
        if prior.required != current.required {
            return changed("required status changed", "required");
        }
        if !prior.approved || !current.approved {
            return changed("approval missing or changed", "approved");
        }
        if self.before.solver_version != self.after.solver_version {
            return changed("solver version changed", "solver_version");
        }
        if previous.outcome != Outcome::Proven {
            return changed("no prior proof", "outcome");
        }
        None
    }
}
