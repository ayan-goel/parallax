//! Verify each manifest entry independently, retaining the exact solver obligations.

mod cache;
mod consistency;
pub(crate) use consistency::violates;
pub mod evidence;
pub use cache::{CacheOptions, CacheRecord, CacheSummary};

use std::time::{Duration, Instant};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{
    compile::compile,
    eval::{replay, Evaluation},
    ir::{Field, Goal, Program, Requirement, Specification},
    policy::{decide, Claim, Decision, Outcome},
    smt,
    solver::{self, Answer},
};

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub decision: Decision,
    pub exit_code: u8,
    pub version: u32,
    pub target: &'static str,
    pub engine_version: &'static str,
    pub spec_sha256: String,
    pub model_sha256: String,
    pub scope: String,
    pub inputs: Vec<Field>,
    pub outputs: Vec<Field>,
    pub timeout_ms: u64,
    pub solver_version: Option<String>,
    pub diagnostic: Option<String>,
    pub results: Vec<Finding>,
    pub smt_prefix: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache: Option<CacheSummary>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Finding {
    #[serde(flatten)]
    pub requirement: Requirement,
    pub outcome: Outcome,
    pub reason: Option<String>,
    pub witness: Option<Evaluation>,
    pub queries: Vec<Query>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache: Option<CacheRecord>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Query {
    pub purpose: &'static str,
    pub elapsed_ms: u128,
    pub suffix: String,
    pub status: &'static str,
    /// SAT assignments are in input declaration order, including unconfirmed ones.
    pub assignment: Option<Vec<String>>,
}

struct Session<'a> {
    system_sha256: Option<&'a str>,
    spec: &'a Specification,
    program: &'a Program,
    prefix: &'a str,
    timeout: Duration,
}

#[derive(Default)]
struct Evidence {
    challenges: Vec<(usize, usize)>,
    queries: Vec<Query>,
    cache: Option<CacheRecord>,
    witness: Option<Evaluation>,
}

type Failure = (Outcome, String);

impl Session<'_> {
    async fn query(
        &self,
        evidence: &mut Evidence,
        purpose: &'static str,
        suffix: String,
    ) -> Result<Option<Evaluation>, Failure> {
        let query = format!("{}{suffix}", self.prefix);
        let start = Instant::now();
        let answer = solver::solve(&query, self.spec.inputs.len(), self.timeout).await;
        let elapsed_ms = start.elapsed().as_millis();
        let status = match &answer {
            Answer::Sat(_) => "sat",
            Answer::Unsat => "unsat",
            Answer::Unknown(_) => "unknown",
            Answer::Error(_) => "error",
        };
        let mut record = Query {
            purpose,
            elapsed_ms,
            suffix,
            status,
            assignment: None,
        };
        let result = match answer {
            Answer::Unsat => Ok(None),
            Answer::Unknown(reason) => Err((Outcome::Unknown, reason)),
            Answer::Error(reason) => Err((Outcome::InfrastructureError, reason)),
            Answer::Sat(values) => {
                let replayed = replay(self.spec, self.program, &values);
                record.assignment = Some(values);
                replayed
                    .map(Some)
                    .map_err(|e| (Outcome::Unknown, format!("invalid assignment: {e}")))
            }
        };
        if let Ok(Some(point)) = &result {
            evidence.observe(self, point, evidence.queries.len());
        }
        evidence.queries.push(record);
        result
    }

    async fn check(
        &self,
        id: &str,
        goal: Goal,
        evidence: &mut Evidence,
    ) -> Result<Outcome, Failure> {
        let [feasibility, violation] = obligations(goal);
        // A false guard would make any implication trivially true. Require a
        // concrete member of the intended region before accepting a proof.
        let sample = self.query(evidence, "feasibility", feasibility).await?;
        let sample = match sample {
            None => {
                return Err((
                    Outcome::Unknown,
                    "guard has no defined satisfying input".into(),
                ))
            }
            Some(point) if point.checks[id].when != Some(true) => {
                return Err((Outcome::Unknown, "guard witness did not replay".into()))
            }
            Some(point) => point,
        };

        // Undefined guards cannot silently shrink the domain. Undefined assertions
        // inside it violate the requirement, including checked arithmetic failures.

        let Some(point) = self.query(evidence, "violation", violation).await? else {
            // A feasible input is also an independent concrete check. Never
            // accept UNSAT if that same sample already falsifies this guarantee.
            if sample.checks[id].assertion != Some(true) {
                evidence.witness = Some(sample);
                return Err((
                    Outcome::InfrastructureError,
                    "solver proof contradicted by feasibility replay".into(),
                ));
            }
            return Ok(Outcome::Proven);
        };
        let check = &point.checks[id];
        match check.when {
            None => Err((
                Outcome::Unknown,
                "guard is undefined on a modeled input".into(),
            )),
            Some(true) if check.assertion != Some(true) => {
                // INVARIANT: only the concrete interpreter can confirm a solver witness.
                evidence.witness = Some(point);
                Ok(Outcome::Refuted)
            }
            _ => Err((Outcome::Unknown, "violation did not replay".into())),
        }
    }
}

fn obligations(goal: Goal) -> [String; 2] {
    let Goal {
        when: w,
        assertion: a,
    } = goal;
    [
        format!("(assert (and ok{w} v{w}))\n(check-sat)"),
        format!("(assert (or (not ok{w}) (and v{w} (or (not ok{a}) (not v{a})))))\n(check-sat)"),
    ]
}

/// Parse the exact bytes bound into the report. A malformed manifest cannot
/// identify its claims reliably and is rejected before creating a report.
pub async fn verify(
    spec_bytes: &[u8],
    model_bytes: &[u8],
    timeout_ms: u64,
) -> Result<Report, String> {
    run(spec_bytes, model_bytes, timeout_ms, None, None).await
}

/// Opt-in report v2 uses isolated obligations. A regular verify run stays v1.
pub async fn verify_cached(
    spec_bytes: &[u8],
    model_bytes: &[u8],
    timeout_ms: u64,
    options: CacheOptions<'_>,
) -> Result<Report, String> {
    run(spec_bytes, model_bytes, timeout_ms, Some(options), None).await
}

pub(crate) async fn verify_state_cached(
    spec: &[u8],
    model: &[u8],
    timeout_ms: u64,
    options: CacheOptions<'_>,
    system_sha256: &str,
) -> Result<Report, String> {
    run(spec, model, timeout_ms, Some(options), Some(system_sha256)).await
}

async fn run(
    spec_bytes: &[u8],
    model_bytes: &[u8],
    timeout_ms: u64,
    options: Option<CacheOptions<'_>>,
    system_sha256: Option<&str>,
) -> Result<Report, String> {
    let started = Instant::now();
    let spec_sha256 = format!("{:x}", Sha256::digest(spec_bytes));
    let model_sha256 = format!("{:x}", Sha256::digest(model_bytes));
    let spec: Specification =
        serde_json::from_slice(spec_bytes).map_err(|e| format!("invalid specification: {e}"))?;
    let model = serde_json::from_slice(model_bytes).map_err(|e| format!("invalid model: {e}"));
    let program = model
        .as_ref()
        .map_err(Clone::clone)
        .and_then(|model| compile(&spec, model));

    let mut solver_version = None;
    let mut prefix = String::new();
    let mut diagnostic = None;
    let mut attempts = Vec::new();
    let preparation = match program.as_ref() {
        Err(reason) => Err((Outcome::Unsupported, reason.clone())),
        Ok(_) if spec.requirements.is_empty() => {
            Err((Outcome::NotRun, "empty requirements".into()))
        }
        Ok(program) => solver::version(Duration::from_secs(5))
            .await
            .map(|version| (program, version))
            .map_err(|error| (Outcome::InfrastructureError, error)),
    };
    match preparation {
        Err((outcome, error)) => {
            diagnostic = Some(error);
            attempts.resize_with(spec.requirements.len(), || {
                (Ok(outcome), Evidence::default())
            });
        }
        Ok((program, version)) => {
            solver_version = Some(version.clone());
            if options.is_none() {
                prefix = smt::encode(program);
            }
            let session = Session {
                system_sha256,
                spec: &spec,
                program,
                prefix: &prefix,
                timeout: Duration::from_millis(timeout_ms),
            };
            let cache = if let (Some(opts), Ok(model)) = (options, model.as_ref()) {
                Some(cache::Context::new(
                    opts,
                    &spec,
                    model,
                    &version,
                    &spec_sha256,
                    &model_sha256,
                )?)
            } else {
                None
            };
            for (req, &goal) in spec.requirements.iter().zip(&program.goals) {
                let mut evidence = Evidence::default();
                let outcome = match &cache {
                    Some(ctx) => ctx.check(&session, req, goal, &mut evidence).await,
                    None => session.check(&req.id, goal, &mut evidence).await,
                };
                attempts.push((outcome, evidence));
            }
            consistency::reconcile(
                &session,
                &mut attempts,
                options,
                &version,
                &spec_sha256,
                &model_sha256,
            )
            .await;
        }
    }

    // Build the decision from the manifest, never just the successful queries.
    let mut attempts = attempts.into_iter();
    let results: Vec<_> = spec
        .requirements
        .into_iter()
        .map(|requirement| {
            let (result, evidence) = attempts
                .next()
                .unwrap_or((Ok(Outcome::NotRun), Evidence::default()));
            let (outcome, reason) = match result {
                Ok(outcome) => (outcome, None),
                Err((outcome, reason)) => (outcome, Some(reason)),
            };
            Finding {
                requirement,
                outcome,
                reason,
                witness: evidence.witness,
                queries: evidence.queries,
                cache: evidence.cache,
            }
        })
        .collect();
    let claims: Vec<_> = results
        .iter()
        .map(|f| Claim {
            required: f.requirement.required,
            approved: f.requirement.approved,
            attempts: std::slice::from_ref(&f.outcome),
        })
        .collect();
    let decision = decide(&claims);
    Ok(Report {
        decision,
        exit_code: decision.exit_code(),
        version: if options.is_some() { 2 } else { 1 },
        target: "model_only",
        engine_version: env!("CARGO_PKG_VERSION"),
        spec_sha256,
        model_sha256,
        scope: spec.scope,
        inputs: spec.inputs,
        outputs: spec.outputs,
        timeout_ms,
        solver_version,
        diagnostic,
        cache: options.map(|o| CacheSummary::new(&results, started, o.fresh)),
        results,
        smt_prefix: prefix,
    })
}
