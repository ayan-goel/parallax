use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{assessment::Assessment, limits, probe::Probe};
use crate::{
    ir::{Expr, Specification},
    policy::{Decision, Outcome},
    verify::{verify, Report},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    version: u32,
    pub(super) id: String,
    cases: Vec<Expr>,
}

#[derive(Debug, Serialize)]
pub struct SplitReport {
    pub version: u32,
    pub target: &'static str,
    pub release_authority: bool,
    pub id: String,
    pub plan_sha256: String,
    pub original: Report,
    pub obligations: Report,
    pub exit_code: u8,
    pub diagnostic: Option<String>,
}

fn union(cases: &[Expr]) -> Value {
    if let [case] = cases {
        return json!(case);
    }
    let (left, right) = cases.split_at(cases.len() / 2);
    json!({"or":[union(left),union(right)]})
}

impl Plan {
    pub(super) fn expand(&self, spec_bytes: &[u8]) -> Result<Vec<u8>, String> {
        if self.version != 1 || !(2..=16).contains(&self.cases.len()) {
            return Err("split plan v1 requires 2 to 16 cases".into());
        }
        let spec: Specification = serde_json::from_slice(spec_bytes).map_err(|e| e.to_string())?;
        let goal = spec
            .requirements
            .iter()
            .find(|r| r.id == self.id && r.required)
            .ok_or("split target must name a required claim")?;

        // Strict OR also demands that every case predicate be defined inside
        // the original region. Outside it the predicates have no obligations.
        let mut claims = vec![json!({
            "id":"SPLIT-COVERAGE", "revision":goal.revision, "required":true, "approved":false,
            "description":format!("Cases cover every input admitted by {}.", self.id),
            "when":goal.when, "assert":union(&self.cases)
        })];
        for (i, case) in self.cases.iter().enumerate() {
            claims.push(json!({
                "id":format!("SPLIT-{}", i+1), "revision":goal.revision,
                "required":true, "approved":false,
                "description":format!("Check {} in case {}.", self.id, i+1),
                "when":{"if":[goal.when,case,{"bool":false}]}, "assert":goal.assert
            }));
        }
        // Use a separate manifest. Freshly checked subgoals inherit the
        // original assertion, never the reviewer's approval.
        serde_json::to_vec(&json!({
            "version":spec.version, "scope":spec.scope, "inputs":spec.inputs,
            "outputs":spec.outputs,"definitions":spec.definitions,"requirements":claims
        }))
        .map_err(|e| e.to_string())
    }
}

pub(super) fn classify(
    original: &Assessment,
    obligations: &Assessment,
    id: &str,
    original_probe: Option<&Probe>,
    case_probe: Option<&Probe>,
) -> (u8, Option<String>) {
    if original.decision == Decision::Error || obligations.decision == Decision::Error {
        return (3, Some("verification infrastructure error".into()));
    }
    if let Some(claim) = original_probe.and_then(|p| p.conflict(original)) {
        return (
            3,
            Some(format!(
                "split sample contradicts proof of original {claim}"
            )),
        );
    }
    if let Some(claim) = case_probe.and_then(|p| p.conflict(obligations)) {
        return (
            3,
            Some(format!("original sample contradicts proof of {claim}")),
        );
    }
    let target = original.results.iter().find(|r| r.id == id).unwrap();
    // A coverage counterexample only refutes the plan. A case refutation
    // has the original assertion and guard, so it also refutes the target.
    let case_failed = obligations
        .results
        .iter()
        .skip(1)
        .any(|r| r.outcome == Outcome::Refuted);
    if (target.outcome == Outcome::Proven && case_failed)
        || (target.outcome == Outcome::Refuted && obligations.proven())
    {
        return (
            3,
            Some("split evidence contradicts the original claim".into()),
        );
    }
    if original.decision == Decision::Fail {
        return (
            1,
            Some("the original model violates a required claim".into()),
        );
    }
    if !original.complete() || !original.proven() || !obligations.proven() {
        return (2, Some("all original claims need approval and proof, and coverage and every case must be proven".into()));
    }
    (0, None)
}

/// Verify the full original manifest and independently check a proposed
/// decomposition. Overlap is allowed. Each case must be feasible.
pub async fn split(
    spec: &[u8],
    model: &[u8],
    plan: &[u8],
    timeout_ms: u64,
) -> Result<SplitReport, String> {
    limits([spec, model, plan])?;
    super::Baseline::check(spec, model, timeout_ms)
        .await?
        .split(plan)
        .await
}

impl super::Baseline<'_> {
    pub async fn split(self, plan: &[u8]) -> Result<SplitReport, String> {
        let Self {
            spec,
            model,
            timeout_ms,
            original,
        } = self;
        limits([spec, model, plan])?;
        let plan_sha256 = format!("{:x}", Sha256::digest(plan));
        let plan: Plan =
            serde_json::from_slice(plan).map_err(|e| format!("invalid split plan: {e}"))?;
        let expanded = plan.expand(spec)?;
        let obligations = verify(&expanded, model, timeout_ms).await?;
        let (exit_code, diagnostic) = classify(
            &Assessment::from(&original),
            &Assessment::from(&obligations),
            &plan.id,
            Probe::live(spec, model, &original, &obligations)?.as_ref(),
            Probe::live(&expanded, model, &obligations, &original)?.as_ref(),
        );
        Ok(SplitReport {
            version: 1,
            target: "case_split",
            release_authority: false,
            id: plan.id,
            plan_sha256,
            original,
            obligations,
            exit_code,
            diagnostic,
        })
    }
}
