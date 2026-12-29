//! Local opt-in evidence reuse. Only the checked single-goal encoder can supply keys.
use std::{path::Path, time::Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{obligations, Evidence, Failure, Finding, Query, Session};
use crate::{
    eval::replay,
    impact::Graph,
    ir::{Goal, Model, Requirement, Specification},
    policy::Outcome,
    slice, store,
};

#[derive(Clone, Copy)]
pub struct CacheOptions<'a> {
    /// Private directory and ancestors controlled by the local user.
    pub dir: &'a Path,
    /// Recompute even on a hit and detect contradictions before publishing evidence.
    pub fresh: bool,
}

#[derive(Debug, Serialize)]
pub struct CacheSummary {
    pub forced_fresh: bool,
    pub fresh: usize,
    pub reused: usize,
    pub solver_calls: usize,
    pub elapsed_ms: u128,
}

impl CacheSummary {
    pub(super) fn new(findings: &[Finding], start: Instant, forced_fresh: bool) -> Self {
        let mut summary = Self {
            forced_fresh,
            fresh: 0,
            reused: 0,
            solver_calls: 0,
            elapsed_ms: start.elapsed().as_millis(),
        };
        for record in findings.iter().filter_map(|f| f.cache.as_ref()) {
            summary.solver_calls += record.solver_calls;
            if record.reused {
                summary.reused += 1;
            } else {
                summary.fresh += 1;
            }
        }
        summary
    }
}

#[derive(Debug, Serialize)]
pub struct CacheRecord {
    pub key: String,
    pub reused: bool,
    pub reason: String,
    pub solver_calls: usize,
    pub origin_spec_sha256: String,
    pub origin_model_sha256: String,
    pub smt_prefix: String,
}

// A cache file can encode only one kind of successful attempt. Never deserialize
// a release verdict, requirement approval or executable instructions from it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    spec_sha256: String,
    model_sha256: String,
    prefix: String,
    suffixes: [String; 2],
    assignment: Vec<String>,
    times_ms: [u128; 2],
}

impl Proof {
    fn validate(&self, session: &Session<'_>, id: &str, goal: Goal) -> Result<(), String> {
        let digest = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
        if !digest(&self.spec_sha256)
            || !digest(&self.model_sha256)
            || self.prefix != session.prefix
            || self.suffixes != obligations(goal)
        {
            return Err("stored query or provenance mismatch".into());
        }
        // A cached UNSAT answer is eligible only if the original feasibility
        // assignment still enters this guard in the current full interpreter.
        let sample = replay(session.spec, session.program, &self.assignment)?;
        if sample.checks[id].when != Some(true) || sample.checks[id].assertion != Some(true) {
            return Err("feasibility replay failed".into());
        }
        Ok(())
    }

    fn restore(self, record: &mut CacheRecord, evidence: &mut Evidence) {
        record.reused = true;
        record.reason = "identical obligation and validated feasibility".into();
        record.origin_spec_sha256 = self.spec_sha256;
        record.origin_model_sha256 = self.model_sha256;
        let [first, second] = self.suffixes;
        evidence.queries = vec![
            Query {
                purpose: "feasibility",
                elapsed_ms: self.times_ms[0],
                suffix: first,
                status: "sat",
                assignment: Some(self.assignment),
            },
            Query {
                purpose: "violation",
                elapsed_ms: self.times_ms[1],
                suffix: second,
                status: "unsat",
                assignment: None,
            },
        ];
    }
}

pub(super) struct Context<'a> {
    options: CacheOptions<'a>,
    facts: Graph,
    solver: &'a str,
    spec_hash: &'a str,
    model_hash: &'a str,
}

pub(super) fn identity(
    facts: &Graph,
    solver: &str,
    session: &Session<'_>,
    req: &Requirement,
    goal: Goal,
) -> String {
    // Version the semantics as well as checking exact query bytes. All input
    // bounds, referenced definitions, scope and approval belong to the key.
    let spec = session.spec;
    let identity = (
        "parallax-checked-v1/sliced-z3-v1",
        env!("CARGO_PKG_VERSION"),
        solver,
        session.timeout.as_millis(),
        spec.version,
        &spec.scope,
        &spec.inputs,
        &spec.outputs,
        req,
        facts.relevant(&req.id),
        session.prefix,
        obligations(goal),
    );
    let bytes = serde_json::to_vec(&identity).expect("serializable typed obligation");
    format!("{:x}", Sha256::digest(bytes))
}

impl<'a> Context<'a> {
    pub(super) fn new(
        options: CacheOptions<'a>,
        spec: &Specification,
        model: &Model,
        solver: &'a str,
        spec_hash: &'a str,
        model_hash: &'a str,
    ) -> Result<Self, String> {
        Ok(Self {
            options,
            facts: Graph::validated(spec, model)?,
            solver,
            spec_hash,
            model_hash,
        })
    }

    async fn lookup(
        &self,
        session: &Session<'_>,
        req: &Requirement,
        goal: Goal,
        key: &str,
    ) -> Result<Option<Proof>, String> {
        if session.timeout.is_zero() {
            return Err("zero query budget".into());
        }
        if !req.approved {
            return Err("draft requirement".into());
        }
        let Some(bytes) = store::read(self.options.dir, key).await? else {
            return Ok(None);
        };
        let proof: Proof = serde_json::from_slice(&bytes).map_err(|_| "malformed proof record")?;
        proof.validate(session, &req.id, goal)?;
        Ok(Some(proof))
    }

    pub(super) async fn check(
        &self,
        full: &Session<'_>,
        req: &Requirement,
        goal: Goal,
        evidence: &mut Evidence,
    ) -> Result<Outcome, Failure> {
        let (prefix, goal) = slice::isolated(full.program, goal);
        let session = Session {
            prefix: &prefix,
            ..*full
        };
        let key = identity(&self.facts, self.solver, &session, req, goal);
        let mut record = CacheRecord {
            key,
            reused: false,
            reason: String::new(),
            solver_calls: 0,
            origin_spec_sha256: self.spec_hash.into(),
            origin_model_sha256: self.model_hash.into(),
            smt_prefix: String::new(),
        };
        let prior = self.lookup(&session, req, goal, &record.key).await;
        let previous = match &prior {
            Ok(Some(proof)) => Some((proof.spec_sha256.clone(), proof.model_sha256.clone())),
            _ => None,
        };
        match prior {
            Ok(Some(proof)) if !self.options.fresh => {
                proof.restore(&mut record, evidence);
                record.smt_prefix = prefix;
                evidence.cache = Some(record);
                return Ok(Outcome::Proven);
            }
            Ok(Some(_)) => record.reason = "forced fresh check".into(),
            Ok(None) => record.reason = "no matching proof".into(),
            Err(reason) if reason == store::QUARANTINED => {
                record.reason = reason.clone();
                record.smt_prefix = prefix;
                evidence.cache = Some(record);
                return Err((Outcome::InfrastructureError, reason));
            }
            Err(reason) => record.reason = reason,
        }
        let mut outcome = session.check(&req.id, goal, evidence).await;
        if !session.timeout.is_zero() {
            record.solver_calls = evidence.queries.len();
        }
        let conflicts = evidence.queries.iter().any(|q| {
            matches!(
                (q.purpose, q.status),
                ("feasibility", "unsat") | ("violation", "sat")
            )
        }) || evidence.witness.is_some();
        if let Some((old_spec, old_model)) = previous.filter(|_| conflicts) {
            // A forced rerun can reveal a contradictory definitive result.
            // Quarantine the old proof and retain the new witness for investigation.
            let mut reason = "fresh evidence contradicts cached proof".to_owned();
            let details = serde_json::json!({
                "version":1, "key":record.key,
                "prior_spec_sha256":old_spec, "prior_model_sha256":old_model,
                "spec_sha256":self.spec_hash, "model_sha256":self.model_hash,
                "requirement":req.id, "solver":self.solver
            });
            if let Err(e) =
                store::quarantine(self.options.dir, &record.key, &details.to_string()).await
            {
                reason.push_str(&format!(
                    "; failed to quarantine, retire this directory: {e}"
                ));
            }
            record.reason = reason.clone();
            outcome = Err((Outcome::InfrastructureError, reason));
        } else if req.approved && matches!(outcome, Ok(Outcome::Proven)) {
            let queries = &evidence.queries;
            let proof = Proof {
                spec_sha256: self.spec_hash.into(),
                model_sha256: self.model_hash.into(),
                prefix: prefix.clone(),
                suffixes: obligations(goal),
                assignment: queries[0].assignment.clone().expect("replayed feasibility"),
                times_ms: [queries[0].elapsed_ms, queries[1].elapsed_ms],
            };
            let payload = serde_json::to_vec(&proof).expect("serializable proof");
            if let Err(e) = store::write(self.options.dir, &record.key, &payload).await {
                record.reason.push_str(&format!("; storage skipped: {e}"));
                if e == store::QUARANTINED {
                    outcome = Err((Outcome::InfrastructureError, e));
                }
            }
        }
        record.smt_prefix = prefix;
        evidence.cache = Some(record);
        outcome
    }
}
