//! The interpreter observes every claim at every assignment. A concrete
//! counterexample invalidates a proof even if a different query supplied it.
use super::{replay, CacheOptions, Evaluation, Evidence, Failure, Outcome, Session};
use crate::{eval::Observation, store};
use serde_json::json;

pub(super) fn violates(check: &Observation) -> bool {
    check.when.is_none() || (check.when == Some(true) && check.assertion != Some(true))
}

impl Evidence {
    // Keep only two indices per disagreement. The typed assignment remains
    // in its query and can regenerate a complete witness if a proof conflicts.
    pub(super) fn observe(&mut self, session: &Session<'_>, point: &Evaluation, query: usize) {
        for (index, req) in session.spec.requirements.iter().enumerate() {
            if violates(&point.checks[&req.id]) {
                self.challenges.push((index, query));
            }
        }
    }
}

type Attempt = (Result<Outcome, Failure>, Evidence);

pub(super) async fn reconcile(
    session: &Session<'_>,
    attempts: &mut [Attempt],
    options: Option<CacheOptions<'_>>,
    solver: &str,
    spec_hash: &str,
    model_hash: &str,
) {
    // Wait until all outcomes exist. Otherwise a later proof could escape an
    // earlier refutation merely by moving its requirement in the manifest.
    let mut first = vec![None; attempts.len()];
    for (source, (_, evidence)) in attempts.iter().enumerate() {
        for &(target, query) in &evidence.challenges {
            first[target].get_or_insert((source, query));
        }
    }
    for (target, conflict) in first.into_iter().enumerate() {
        let Some((source, query)) = conflict else {
            continue;
        };
        if !matches!(attempts[target].0, Ok(Outcome::Proven)) {
            continue;
        }
        let req = &session.spec.requirements[target];
        let origin = &session.spec.requirements[source].id;
        let sample = &attempts[source].1.queries[query];
        let purpose = sample.purpose;
        let assignment = sample.assignment.as_deref().expect("observed assignment");
        let point =
            replay(session.spec, session.program, assignment).expect("already interpreted sample");
        let (outcome, evidence) = &mut attempts[target];
        let mut reason = format!(
            "proof of {} contradicted by {origin} {purpose} sample",
            req.id
        );
        if let (Some(options), Some(record)) = (options, &mut evidence.cache) {
            // Only approved proofs can have been published. Invalidate the key
            // even on a warm hit, preserving both historical and current digests.
            if req.approved {
                let details = json!({
                    "version":1,"key":record.key,"requirement":req.id,"solver":solver,
                    "prior_fact":"proven","prior_spec_sha256":record.origin_spec_sha256,
                    "prior_model_sha256":record.origin_model_sha256,
                    "fact":"violation","spec_sha256":spec_hash,"model_sha256":model_hash,
                    "sample_requirement":origin,"sample_purpose":purpose
                });
                if let Err(e) =
                    store::quarantine(options.dir, &record.key, &details.to_string()).await
                {
                    reason.push_str(&format!(
                        "; failed to quarantine, retire this directory: {e}"
                    ));
                }
            }
            record.reason.clone_from(&reason);
        }
        evidence.witness = Some(point);
        *outcome = Err((Outcome::InfrastructureError, reason));
    }
}
