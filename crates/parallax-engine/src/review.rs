//! Compare a proposed manifest against a separately trusted reviewed revision.

pub mod evidence;
mod pair;
mod query;

use std::{collections::BTreeMap, time::Duration};

use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{
    ir::{Requirement, Specification},
    solver,
};
use pair::Pair;
pub use query::{ReviewCheck, Witness};

#[derive(Debug, Serialize)]
pub struct ReviewReport {
    pub version: u32,
    pub target: &'static str,
    pub exit_code: u8,
    pub before_sha256: String,
    pub after_sha256: String,
    pub before_context: Value,
    pub after_context: Value,
    pub claims: Vec<ClaimReview>,
    pub diagnostic: Option<String>,
    pub timeout_ms: u64,
    pub solver_version: Option<String>,
    pub assignment_order: Vec<String>,
    pub smt_prefix: String,
}

#[derive(Debug, Serialize)]
pub struct ClaimReview {
    pub id: String,
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub changes: Vec<Change>,
    pub approval_retained: bool,
    pub checks: Vec<ReviewCheck>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Added,
    Deleted,
    Scope,
    Inputs,
    Outputs,
    Revision,
    Description,
    Downgraded,
    Promoted,
    Approval,
    Guard,
    Assertion,
}

struct Manifest {
    spec: Specification,
    context: Value,
    definitions: BTreeMap<String, Value>,
    indices: BTreeMap<String, usize>,
}

impl Manifest {
    fn parse(raw: &[u8]) -> Result<Self, String> {
        let spec: Specification = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
        pair::validate(&spec)?;
        let definitions = spec
            .definitions
            .iter()
            .map(|b| (b.name.clone(), json!(b.value)))
            .collect();
        let indices = spec
            .requirements
            .iter()
            .enumerate()
            .map(|(i, r)| (r.id.clone(), i))
            .collect();
        let context = json!({"scope":spec.scope,"inputs":spec.inputs,"outputs":spec.outputs,"definitions":spec.definitions,"version":spec.version});
        Ok(Self {
            spec,
            context,
            definitions,
            indices,
        })
    }

    fn get(&self, id: &str) -> Option<&Requirement> {
        self.indices.get(id).map(|&i| &self.spec.requirements[i])
    }

    fn expression(&self, expr: &Value) -> BTreeMap<&str, &Value> {
        // A reference can change meaning while its spelling stays fixed.
        // Walk each definition once to bound the cost on shared DAGs.
        let mut stack = vec![expr];
        let mut used = BTreeMap::new();
        while let Some(value) = stack.pop() {
            match value {
                Value::Object(map) => {
                    if let Some(Value::String(name)) = map.get("ref") {
                        if let Some((key, body)) = self.definitions.get_key_value(name) {
                            if used.insert(key.as_str(), body).is_none() {
                                stack.push(body);
                            }
                        }
                    } else {
                        stack.extend(map.values());
                    }
                }
                Value::Array(items) => stack.extend(items),
                _ => {}
            }
        }
        used
    }

    fn review(&self, new: &Self, id: &str) -> ClaimReview {
        use Change::*;
        let before = self.get(id).map(|r| json!(r));
        let after = new.get(id).map(|r| json!(r));
        let mut changes = Vec::new();
        match (&before, &after) {
            (None, _) => changes.push(Added),
            (_, None) => changes.push(Deleted),
            (Some(a), Some(b)) => {
                for (key, change) in [("scope", Scope), ("inputs", Inputs), ("outputs", Outputs)] {
                    if self.context[key] != new.context[key] {
                        changes.push(change);
                    }
                }
                for (key, change) in [
                    ("revision", Revision),
                    ("description", Description),
                    ("approved", Approval),
                ] {
                    if a[key] != b[key] {
                        changes.push(change);
                    }
                }
                if a["required"] != b["required"] {
                    changes.push(if a["required"] == true {
                        Downgraded
                    } else {
                        Promoted
                    });
                }
                for (key, change) in [("when", Guard), ("assert", Assertion)] {
                    if a[key] != b[key] || self.expression(&a[key]) != new.expression(&b[key]) {
                        changes.push(change);
                    }
                }
            }
        }
        // Only the baseline has review authority. Equivalence, reusing an ID or
        // setting approved=true in the proposal cannot carry approval across edits.
        let approval_retained = changes.is_empty() && self.get(id).is_some_and(|r| r.approved);
        ClaimReview {
            id: id.to_owned(),
            before,
            after,
            changes,
            approval_retained,
            checks: Vec::new(),
        }
    }
}

/// Return 0 only for unchanged approved claims with at least one required entry.
/// A review-needed or unresolved comparison returns 2. Solver failures return 3.
/// This does not issue a release decision or mutate either manifest.
pub async fn compare(
    old_spec: &[u8],
    new_spec: &[u8],
    timeout_ms: u64,
) -> Result<ReviewReport, String> {
    let (mut report, work) = prepare(old_spec, new_spec, timeout_ms)?;
    let Some(work) = work else {
        return Ok(report);
    };
    match solver::version(Duration::from_secs(5)).await {
        Ok(version) => report.solver_version = Some(version),
        Err(reason) => {
            report.exit_code = 3;
            report.diagnostic = Some(reason);
            return Ok(report);
        }
    }
    let budget = Duration::from_millis(timeout_ms);
    for site in work.sites {
        let claim = &mut report.claims[site.row];
        claim.checks = work
            .pair
            .checks(&claim.id, site.old, site.new, budget)
            .await;
        if claim.checks.iter().any(|q| q.status == "error") {
            report.exit_code = 3;
        }
    }
    report.smt_prefix = work.pair.prefix;
    report.assignment_order = work.pair.order;
    Ok(report)
}

struct Site {
    row: usize,
    old: usize,
    new: usize,
}

struct Work {
    pair: Pair,
    sites: Vec<Site>,
}

// Build the reviewed claim order and all required comparisons from the
// two manifests alone. A saved result cannot select which questions to ask.
fn prepare(
    old_spec: &[u8],
    new_spec: &[u8],
    timeout_ms: u64,
) -> Result<(ReviewReport, Option<Work>), String> {
    let old =
        Manifest::parse(old_spec).map_err(|e| format!("invalid baseline specification: {e}"))?;
    let new =
        Manifest::parse(new_spec).map_err(|e| format!("invalid proposal specification: {e}"))?;
    let removed = old
        .spec
        .requirements
        .iter()
        .filter(|r| !new.indices.contains_key(&r.id));
    let claims: Vec<_> = new
        .spec
        .requirements
        .iter()
        .chain(removed)
        .map(|r| old.review(&new, &r.id))
        .collect();

    let required = new.spec.requirements.iter().any(|r| r.required);
    let trusted = required && claims.iter().all(|r| r.approval_retained);
    let mut report = ReviewReport {
        version: 1,
        target: "spec_review",
        exit_code: if trusted { 0 } else { 2 },
        before_sha256: format!("{:x}", Sha256::digest(old_spec)),
        after_sha256: format!("{:x}", Sha256::digest(new_spec)),
        before_context: old.context,
        after_context: new.context,
        claims,
        diagnostic: (!required).then(|| "proposal has no required claims".into()),
        timeout_ms,
        solver_version: None,
        assignment_order: Vec::new(),
        smt_prefix: String::new(),
    };
    // Keep structural changes visible even when there is no common domain.
    if ["inputs", "outputs", "scope"]
        .iter()
        .any(|key| report.before_context[key] != report.after_context[key])
    {
        report.diagnostic = Some("unresolved comparison: changed interface or scope".into());
        return Ok((report, None));
    }
    let sites: Vec<_> = report
        .claims
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            r.changes.contains(&Change::Guard) || r.changes.contains(&Change::Assertion)
        })
        .map(|(row, r)| Site {
            row,
            old: old.indices[&r.id],
            new: new.indices[&r.id],
        })
        .collect();
    if sites.is_empty() {
        return Ok((report, None));
    }
    match Pair::build(old.spec, new.spec) {
        Ok(pair) => Ok((report, Some(Work { pair, sites }))),
        Err(reason) => {
            report.diagnostic = Some(format!("unresolved comparison: {reason}"));
            Ok((report, None))
        }
    }
}
