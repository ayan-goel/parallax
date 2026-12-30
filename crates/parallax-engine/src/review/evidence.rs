//! Reconstruct the structural review and symbolic witnesses before issuing
//! any local query. A confirmed policy change still requires review.
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{prepare, query::Question, ReviewCheck, ReviewReport, Work};
use crate::{solver, verify::evidence::parse_document};

#[derive(Serialize)]
pub struct Audit {
    pub version: u32,
    pub target: &'static str,
    pub report_sha256: String,
    pub release_authority: bool,
    pub exit_code: u8,
    pub saved_exit_code: Option<u8>,
    pub queries_replayed: usize,
    pub witnesses_checked: usize,
    pub solver_agreement: &'static str,
    pub diagnostic: Option<String>,
}

/// Audit a complete specification review against the caller's two manifests.
/// A successful replay never approves a proposal or changes the original exit.
pub async fn audit(report: &[u8], before: &[u8], after: &[u8], timeout_ms: u64) -> Audit {
    let mut result = Audit {
        version: 1,
        target: "spec_review_replay",
        report_sha256: format!("{:x}", Sha256::digest(report)),
        release_authority: false,
        exit_code: 2,
        saved_exit_code: None,
        queries_replayed: 0,
        witnesses_checked: 0,
        solver_agreement: "not_checked",
        diagnostic: None,
    };
    match result.run(report, before, after, timeout_ms).await {
        Ok(()) => result.exit_code = 0,
        Err(reason) => result.diagnostic = Some(reason),
    }
    result
}

impl Audit {
    async fn run(
        &mut self,
        bytes: &[u8],
        before: &[u8],
        after: &[u8],
        timeout_ms: u64,
    ) -> Result<(), String> {
        if before.len() > 1024 * 1024 || after.len() > 1024 * 1024 {
            return Err("review input exceeds 1 MiB".into());
        }
        let saved = parse_document(bytes)?;
        self.saved_exit_code = saved["exit_code"]
            .as_u64()
            .and_then(|code| code.try_into().ok());
        let (mut expected, work) = prepare(before, after, timeout_ms)?;
        if expected.diagnostic.is_some() {
            return Err("review has no required claims or an unresolved comparison".into());
        }
        if let Some(work) = &work {
            if timeout_ms == 0 {
                return Err("zero budget cannot establish a semantic review".into());
            }
            self.reproduce(&saved, &mut expected, work)?;
        }
        // Build the entire expected wire object, including empty lists, nulls,
        // approvals and deletion order. No extra stage or field is admissible.
        if json!(expected) != saved {
            return Err("review identities, changes, checks or decision differ".into());
        }
        let Some(work) = work else {
            self.solver_agreement = "not_required";
            return Ok(());
        };
        let version = solver::version(Duration::from_secs(5))
            .await
            .inspect_err(|_| self.exit_code = 3)?;
        if expected.solver_version.as_ref() != Some(&version) {
            return Err("solver version mismatch".into());
        }
        let budget = Duration::from_millis(timeout_ms);
        for site in work.sites {
            let claim = &expected.claims[site.row];
            let fresh = work
                .pair
                .checks(&claim.id, site.old, site.new, budget)
                .await;
            self.queries_replayed += fresh.len();
            for (new, old) in fresh.iter().zip(&claim.checks) {
                // A reproduced undefined guard leaves live coverage unresolved,
                // but its concrete assignment still refutes a saved UNSAT answer.
                let status = if new.witness.is_some() {
                    "witness"
                } else {
                    new.status
                };
                match status {
                    "error" => {
                        self.exit_code = 3;
                        self.solver_agreement = "failed";
                        return Err(format!("{}: solver execution failed", claim.id));
                    }
                    "unsat" | "witness" if status == old.status => (),
                    "unsat" | "witness" => {
                        self.exit_code = 3;
                        self.solver_agreement = "failed";
                        return Err(format!(
                            "{}: contradictory {} answer",
                            claim.id, old.purpose
                        ));
                    }
                    _ => {
                        self.solver_agreement = "inconclusive";
                        return Err(format!("{}: unresolved {} check", claim.id, old.purpose));
                    }
                }
            }
        }
        self.solver_agreement = "passed";
        Ok(())
    }

    fn reproduce(
        &mut self,
        saved: &Value,
        expected: &mut ReviewReport,
        work: &Work,
    ) -> Result<(), String> {
        let pair = &work.pair;
        expected.assignment_order.clone_from(&pair.order);
        expected.smt_prefix.clone_from(&pair.prefix);
        expected.solver_version = Some(
            saved["solver_version"]
                .as_str()
                .ok_or("missing solver version")?
                .to_owned(),
        );
        for site in &work.sites {
            let claim = &mut expected.claims[site.row];
            let checks = saved["claims"][site.row]["checks"]
                .as_array()
                .ok_or("missing policy checks")?;
            let questions = pair.questions(site.old, site.new);
            if checks.len() != questions.len() {
                return Err("incorrect policy check count".into());
            }
            for ((question, purpose, suffix), raw) in questions.into_iter().zip(checks) {
                let mut check = ReviewCheck {
                    purpose,
                    suffix,
                    status: "unsat",
                    assignment: None,
                    witness: None,
                    reason: None,
                    elapsed_ms: raw["elapsed_ms"]
                        .as_u64()
                        .ok_or("invalid query duration")?
                        .into(),
                };
                match raw["status"].as_str() {
                    Some("unsat") => (),
                    Some("witness") if !matches!(question, Question::Undefined) => {
                        let values: Vec<String> = serde_json::from_value(raw["assignment"].clone())
                            .map_err(|_| "invalid symbolic assignment")?;
                        check.witness = Some(pair.confirm(&claim.id, question, &values)?);
                        check.assignment = Some(values);
                        check.status = "witness";
                        if json!(check) != *raw {
                            return Err("symbolic witness or question differs".into());
                        }
                        self.witnesses_checked += 1;
                    }
                    _ => return Err("inconclusive or invalid policy check".into()),
                }
                claim.checks.push(check);
            }
        }
        Ok(())
    }
}
