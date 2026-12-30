//! Reconstruct a model report's obligations before running any saved query.
//! A matching solver answer is not an independently checked certificate.
mod wire;
pub use wire::parse_document;

use std::time::Duration;

use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use super::{cache, consistency::violates, obligations, Evidence, Session};
use crate::{
    compile::compile,
    eval::replay,
    impact::Graph,
    ir::{Model, Program, Specification},
    policy::{decide, Claim, Outcome},
    slice, smt, solver,
};
use wire::Saved;

#[derive(Debug, Serialize)]
pub struct Audit {
    pub version: u32,
    pub target: &'static str,
    pub release_authority: bool,
    pub report_sha256: String,
    pub exit_code: u8,
    pub spec_matches: bool,
    pub model_matches: bool,
    pub integrity: &'static str,
    pub witnesses: &'static str,
    pub solver_agreement: &'static str,
    pub certificate: &'static str,
    pub saved_decision: Option<String>,
    pub diagnostic: Option<String>,
    pub queries_replayed: usize,
}

fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn ensure(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

/// Audit model-only evidence. The caller controls the expected query timeout.
/// Do not take an execution budget or a solver command from the saved document.
pub async fn audit(report: &[u8], spec: &[u8], model: &[u8], timeout_ms: u64) -> Audit {
    audit_scoped(report, spec, model, timeout_ms, None, &mut |_| {}).await
}

// A compound audit can check both historical and newly chosen samples
// against a second manifest without retaining another copy of every input.
pub type Observer<'a> = dyn FnMut(&[String]) + Send + 'a;

/// Stream historical and new assignments to a caller checking related models.
/// Treat observations as provisional until the returned audit succeeds. This
/// entry point never selects a state namespace or accepts executable settings.
pub async fn audit_observing(
    report: &[u8],
    spec: &[u8],
    model: &[u8],
    timeout_ms: u64,
    observe: &mut Observer<'_>,
) -> Audit {
    audit_scoped(report, spec, model, timeout_ms, None, observe).await
}

// Only the induction adapter supplies the digest of the independently
// selected system. Never recover this namespace from a saved cache key.
pub(crate) async fn audit_scoped(
    report: &[u8],
    spec: &[u8],
    model: &[u8],
    timeout_ms: u64,
    system_sha256: Option<&str>,
    observe: &mut Observer<'_>,
) -> Audit {
    let mut audit = Audit {
        version: 1,
        target: "evidence_replay",
        release_authority: false,
        report_sha256: hash(report),
        exit_code: 2,
        spec_matches: false,
        model_matches: false,
        integrity: "failed",
        witnesses: "not_checked",
        solver_agreement: "not_checked",
        certificate: "unavailable",
        saved_decision: None,
        diagnostic: None,
        queries_replayed: 0,
    };
    match audit
        .run(report, spec, model, timeout_ms, system_sha256, observe)
        .await
    {
        Ok(()) => audit.exit_code = 0,
        Err(reason) => audit.diagnostic = Some(reason),
    }
    audit
}

impl Audit {
    async fn run(
        &mut self,
        report: &[u8],
        spec: &[u8],
        model: &[u8],
        timeout_ms: u64,
        system_sha256: Option<&str>,
        observe: &mut Observer<'_>,
    ) -> Result<(), String> {
        ensure(
            report.len() <= 16 * 1024 * 1024
                && spec.len() <= 1024 * 1024
                && model.len() <= 1024 * 1024,
            "evidence or input exceeds byte limit",
        )?;
        let saved = wire::parse(report)?;
        self.spec_matches = hash(spec) == saved.spec_sha256;
        self.model_matches = hash(model) == saved.model_sha256;
        self.saved_decision = Some(saved.decision.clone());
        ensure(
            self.spec_matches && self.model_matches,
            "input digest mismatch",
        )?;
        ensure(
            saved.target == "model_only"
                && saved.engine_version == env!("CARGO_PKG_VERSION")
                && saved.timeout_ms == timeout_ms
                && timeout_ms > 0
                && saved.diagnostic.is_none(),
            "unsupported target, engine, timeout or incomplete report",
        )?;
        let spec: Specification = serde_json::from_slice(spec).map_err(|e| e.to_string())?;
        let model: Model = serde_json::from_slice(model).map_err(|e| e.to_string())?;
        let program = compile(&spec, &model)?;
        let prefix = if saved.version == 1 {
            smt::encode(&program)
        } else {
            String::new()
        };
        let session = Session {
            system_sha256,
            spec: &spec,
            program: &program,
            prefix: &prefix,
            timeout: Duration::from_millis(timeout_ms),
        };
        let version = saved
            .solver_version
            .as_deref()
            .ok_or("missing solver version")?;
        validate(&saved, &session, &model, version)?;
        self.witnesses = "failed";
        reproduce(&saved, &spec, &program)?;
        self.witnesses = "passed";
        for query in saved.results.iter().flat_map(|row| &row.queries) {
            if let Some(values) = &query.assignment {
                observe(values);
            }
        }
        let current = solver::version(Duration::from_secs(5))
            .await
            .inspect_err(|_| self.exit_code = 3)?;
        ensure(current == version, "solver version mismatch")?;
        self.integrity = "passed";
        self.recheck(&saved, &session, observe).await
    }

    async fn recheck(
        &mut self,
        saved: &Saved,
        full: &Session<'_>,
        observe: &mut Observer<'_>,
    ) -> Result<(), String> {
        for (item, &goal) in saved.results.iter().zip(&full.program.goals) {
            let (prefix, goal) = if saved.version == 2 {
                slice::isolated(full.program, goal)
            } else {
                (full.prefix.to_owned(), goal)
            };
            let session = Session {
                prefix: &prefix,
                ..*full
            };
            let mut evidence = Evidence::default();
            // Session regenerates both queries and checks any new assignment
            // with the full interpreter. Never send untrusted report text to Z3.
            let result = session
                .check(&item.requirement.id, goal, &mut evidence)
                .await;
            self.queries_replayed += evidence.queries.len();
            for query in &evidence.queries {
                if let Some(values) = &query.assignment {
                    observe(values);
                }
            }
            for (index, _) in &evidence.challenges {
                let challenged = &saved.results[*index];
                if challenged.outcome == "proven" {
                    self.exit_code = 3;
                    self.solver_agreement = "failed";
                    return Err(format!(
                        "fresh assignment contradicts proof of {}",
                        challenged.requirement.id
                    ));
                }
            }
            for (old, new) in item.queries.iter().zip(&evidence.queries) {
                if matches!(new.status, "sat" | "unsat") && old.status != new.status {
                    self.exit_code = 3;
                    self.solver_agreement = "failed";
                    return Err(format!(
                        "{}: contradictory {} answer",
                        item.requirement.id, old.purpose
                    ));
                }
            }
            if let Err((outcome, reason)) = result {
                self.solver_agreement = "inconclusive";
                if outcome == Outcome::InfrastructureError {
                    self.exit_code = 3;
                }
                return Err(format!("{}: {reason}", item.requirement.id));
            }
        }
        self.solver_agreement = "passed";
        Ok(())
    }
}

fn validate(saved: &Saved, full: &Session<'_>, model: &Model, version: &str) -> Result<(), String> {
    let spec = full.spec;
    ensure(
        !spec.requirements.is_empty()
            && spec.requirements.len() == saved.results.len()
            && saved.scope == spec.scope
            && json!(saved.inputs) == json!(spec.inputs)
            && json!(saved.outputs) == json!(spec.outputs)
            && saved.smt_prefix == full.prefix,
        "manifest, result count or shared query prefix mismatch",
    )?;
    let facts = if saved.version == 2 {
        Some(Graph::validated(spec, model)?)
    } else {
        None
    };
    let mut outcomes = Vec::new();
    let mut reused = 0;
    for ((req, &goal), item) in spec
        .requirements
        .iter()
        .zip(&full.program.goals)
        .zip(&saved.results)
    {
        ensure(
            json!(item.requirement) == json!(req)
                && item.reason.is_none()
                && item.queries.len() == 2,
            "missing, edited or inconclusive requirement",
        )?;
        let goal = if let Some(graph) = &facts {
            let (prefix, goal) = slice::isolated(full.program, goal);
            let session = Session {
                prefix: &prefix,
                ..*full
            };
            let record = item.cache.as_ref().ok_or("missing cache record")?;
            ensure(
                record.smt_prefix == prefix
                    && record.key == cache::identity(graph, version, &session, req, goal),
                "isolated prefix or cache identity mismatch",
            )?;
            let digest = |v: &str| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit());
            ensure(
                digest(&record.origin_model_sha256) && digest(&record.origin_spec_sha256),
                "invalid origin digest",
            )?;
            if record.reused {
                reused += 1;
                ensure(
                    req.approved && item.outcome == "proven" && record.solver_calls == 0,
                    "invalid reuse claim",
                )?;
            } else {
                ensure(
                    record.solver_calls == 2
                        && record.origin_spec_sha256 == saved.spec_sha256
                        && record.origin_model_sha256 == saved.model_sha256,
                    "invalid fresh record",
                )?;
            }
            goal
        } else {
            goal
        };
        let [sample, violation] = obligations(goal);
        let first = &item.queries[0];
        let second = &item.queries[1];
        ensure(
            first.purpose == "feasibility"
                && first.suffix == sample
                && first.status == "sat"
                && second.purpose == "violation"
                && second.suffix == violation,
            "query mismatch",
        )?;
        outcomes.push(match (item.outcome.as_str(), second.status.as_str()) {
            ("proven", "unsat") => Outcome::Proven,
            ("refuted", "sat") => Outcome::Refuted,
            _ => return Err("inconsistent or inconclusive outcome".into()),
        });
    }
    if let Some(summary) = &saved.cache {
        let fresh = saved.results.len() - reused;
        ensure(
            summary.reused == reused
                && summary.fresh == fresh
                && summary.solver_calls == 2 * fresh
                && (!summary.forced_fresh || reused == 0),
            "cache summary mismatch",
        )?;
    }
    let claims: Vec<_> = spec
        .requirements
        .iter()
        .zip(&outcomes)
        .map(|(req, outcome)| Claim {
            required: req.required,
            approved: req.approved,
            attempts: std::slice::from_ref(outcome),
        })
        .collect();
    let decision = decide(&claims);
    ensure(
        json!(decision) == saved.decision && decision.exit_code() == saved.exit_code,
        "saved decision contradicts evidence",
    )
}

fn reproduce(saved: &Saved, spec: &Specification, program: &Program) -> Result<(), String> {
    // An internally inconsistent document is invalid before any local solver
    // invocation. A new conflicting answer during replay is a separate error.
    let check_all = |point: &crate::eval::Evaluation| {
        for finding in &saved.results {
            let id = &finding.requirement.id;
            if finding.outcome == "proven" && violates(&point.checks[id]) {
                return Err(format!("saved assignment contradicts proof of {id}"));
            }
        }
        Ok(())
    };
    for item in &saved.results {
        let id = &item.requirement.id;
        let evaluate = |i: usize| {
            let values = item.queries[i]
                .assignment
                .as_deref()
                .ok_or("missing assignment")?;
            replay(spec, program, values)
        };
        let sample = evaluate(0)?;
        check_all(&sample)?;
        ensure(
            sample.checks[id].when == Some(true),
            "guard witness did not replay",
        )?;
        if item.outcome == "proven" {
            ensure(
                sample.checks[id].assertion == Some(true)
                    && item.queries[1].assignment.is_none()
                    && item.witness.is_none(),
                "inconsistent proof or unexpected witness",
            )?;
        } else {
            let point = evaluate(1)?;
            check_all(&point)?;
            ensure(
                point.checks[id].when == Some(true)
                    && point.checks[id].assertion != Some(true)
                    && item.witness.as_ref() == Some(&json!(point)),
                "violation witness did not replay",
            )?;
        }
    }
    Ok(())
}
