//! A deliberately small Rust frontend. Release evidence for source is distinct
//! from the nested model proof and includes compiled observations.

pub mod calls;
mod compiler;
pub mod fallible;
pub mod helper;
pub mod inspect;
pub mod modules;
mod parse;
mod point;
pub mod repair;
mod replay_evidence;
pub use point::{replay, Point};
pub use replay_evidence::{audit_source, SourceAudit};

use std::collections::BTreeMap;

use parallax_engine::{
    eval::Evaluator,
    ir::{Binding, Model, Specification, Type},
    policy::{decide, Claim, Decision, Outcome},
    verify::{verify, Report},
};
use serde::Serialize;
use sha2::{Digest, Sha256};

const FRONTEND: &str = concat!(env!("CARGO_PKG_VERSION"), "+chains.1");
const GUARD_FRONTEND: &str = "0.1.0+guards.1";
const PRIOR_FRONTEND: &str = "0.1.0+branches.1";

pub use compiler::Build;
use compiler::Unit;

#[derive(Debug, Serialize)]
pub struct Comparison {
    pub decision: Decision,
    pub exit_code: u8,
    pub target: &'static str,
    pub version: u32,
    pub frontend_version: &'static str,
    pub diagnostic: Option<String>,
    pub spec_sha256: String,
    pub base: Source,
    pub candidate: Source,
    pub results: Vec<SourceFinding>,
    pub compiler: Option<Build>,
    pub replays: Vec<Replay>,
    pub model: Option<Model>,
    pub report: Option<Report>,
}

#[derive(Debug, Serialize)]
pub struct Source {
    pub sha256: String,
    pub function: Option<String>,
    pub start_line: Option<usize>,
    pub end_line: Option<usize>,
    pub output: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SourceFinding {
    pub id: String,
    pub revision: u32,
    pub required: bool,
    pub approved: bool,
    pub outcome: Outcome,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Replay {
    pub id: String,
    pub purpose: &'static str,
    pub inputs: BTreeMap<String, String>,
    pub expected: [u64; 2],
    pub observed: [u64; 2],
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl Source {
    fn new(source: &[u8]) -> Self {
        Self {
            sha256: digest(source),
            function: None,
            start_line: None,
            end_line: None,
            output: None,
        }
    }

    fn lower(
        &mut self,
        bytes: &[u8],
        spec: &Specification,
        index: usize,
        grammar: parse::Grammar,
    ) -> Result<(Unit, Binding), String> {
        let f = parse::translate_with(bytes, &spec.inputs, grammar)?;
        let name = spec.outputs[index].name.clone();
        self.output = Some(name.clone());
        self.function = Some(f.name.clone());
        self.start_line = Some(f.start_line);
        self.end_line = Some(f.end_line);
        Ok((
            Unit {
                name: f.name,
                tokens: f.tokens,
            },
            Binding {
                name,
                value: f.value,
            },
        ))
    }
}

impl Comparison {
    fn new(spec: &Specification, spec_bytes: &[u8], base: &[u8], candidate: &[u8]) -> Self {
        Self {
            version: 1,
            target: "restricted_rust",
            frontend_version: FRONTEND,
            decision: Decision::Incomplete,
            exit_code: 2,
            diagnostic: None,
            spec_sha256: digest(spec_bytes),
            base: Source::new(base),
            candidate: Source::new(candidate),
            compiler: None,
            replays: vec![],
            model: None,
            report: None,
            results: spec
                .requirements
                .iter()
                .map(|r| SourceFinding {
                    id: r.id.clone(),
                    revision: r.revision,
                    required: r.required,
                    approved: r.approved,
                    outcome: Outcome::NotRun,
                    reason: None,
                })
                .collect(),
        }
    }

    fn finish(mut self) -> Self {
        let claims: Vec<_> = self
            .results
            .iter()
            .map(|f| Claim {
                approved: f.approved,
                required: f.required,
                attempts: std::slice::from_ref(&f.outcome),
            })
            .collect();
        self.decision = decide(&claims);
        self.exit_code = self.decision.exit_code();
        self
    }

    fn reject(mut self, outcome: Outcome, reason: String) -> Self {
        self.diagnostic = Some(reason);
        for result in &mut self.results {
            result.outcome = outcome;
        }
        self.finish()
    }

    // Each function gets a distinct module and output binding. Parameters are
    // mapped by both declaration order and name to a shared typed domain.
    fn lower(
        &mut self,
        spec: &Specification,
        base: &[u8],
        candidate: &[u8],
    ) -> Result<(Unit, Unit, Model), String> {
        // Limit generated call sites and their argument count. Both functions
        // return u64, so reject any ambiguity about the observed output pair.
        if !(1..=16).contains(&spec.inputs.len())
            || spec.outputs.len() != 2
            || !spec.outputs.iter().all(|f| f.ty == Type::U64)
        {
            return Err(
                "expected 1–16 inputs and exactly two u64 outputs (base, candidate)".into(),
            );
        }
        let grammar = match self.frontend_version {
            FRONTEND => parse::Grammar::Chains,
            GUARD_FRONTEND => parse::Grammar::Guards,
            PRIOR_FRONTEND => parse::Grammar::Branches,
            _ => return Err("unsupported Rust frontend".into()),
        };
        let (a, first) = self
            .base
            .lower(base, spec, 0, grammar)
            .map_err(|e| format!("base:{e}"))?;
        let (b, second) = self
            .candidate
            .lower(candidate, spec, 1, grammar)
            .map_err(|e| format!("candidate:{e}"))?;
        if a.name != b.name {
            return Err("candidate:1:1 function name differs from baseline".into());
        }
        Ok((
            a,
            b,
            Model {
                version: 1,
                bindings: vec![first, second],
            },
        ))
    }
}

struct Sample {
    id: String,
    purpose: &'static str,
    inputs: BTreeMap<String, String>,
    args: Vec<String>,
    expected: [u64; 2],
}

impl Sample {
    fn new(
        evaluator: &Evaluator<'_>,
        id: &str,
        purpose: &'static str,
        assignment: &[String],
    ) -> Result<Self, String> {
        let spec = evaluator.specification();
        let evaluated = evaluator.ordered(assignment)?;
        let args = spec
            .inputs
            .iter()
            .map(|f| evaluated.inputs[&f.name].clone())
            .collect();
        let mut expected = [0; 2];
        for (i, f) in spec.outputs.iter().enumerate() {
            expected[i] = evaluated.outputs[&f.name]
                .as_deref()
                .ok_or("unexpected undefined source output")?
                .parse()
                .map_err(|_| "unexpected non-u64 output")?;
        }
        Ok(Self {
            id: id.to_owned(),
            purpose,
            inputs: evaluated.inputs,
            args,
            expected,
        })
    }
}

fn samples(spec: &Specification, model: &Model, report: &Report) -> Result<Vec<Sample>, String> {
    let mut samples = vec![];
    // A failed preflight has no solver samples. Preserve its original
    // classification instead of attempting to compile an unsupported model.
    if report.solver_version.is_none() {
        return Ok(samples);
    }
    let evaluator = Evaluator::new(spec, model)?;
    for finding in &report.results {
        for query in &finding.queries {
            let Some(assignment) = &query.assignment else {
                continue;
            };
            // Only well-typed assignments may generate Rust literals. Ignore an
            // inconclusive witness that the original interpreter rejected.
            if finding.outcome == Outcome::Unknown {
                continue;
            }
            samples.push(Sample::new(
                &evaluator,
                &finding.requirement.id,
                query.purpose,
                assignment,
            )?);
        }
    }
    Ok(samples)
}

/// Check two independent, restricted Rust functions against one manifest.
/// Only malformed manifests abort report construction. Unsupported syntax
/// remains visible against each requirement and never reaches compilation.
pub async fn compare(
    spec_bytes: &[u8],
    base: &[u8],
    candidate: &[u8],
    timeout_ms: u64,
) -> Result<Comparison, String> {
    let spec: Specification =
        serde_json::from_slice(spec_bytes).map_err(|e| format!("invalid specification: {e}"))?;
    let mut comparison = Comparison::new(&spec, spec_bytes, base, candidate);
    let (base, candidate, model) = match comparison.lower(&spec, base, candidate) {
        Ok(value) => value,
        Err(e) => return Ok(comparison.reject(Outcome::Unsupported, e)),
    };
    let model_bytes = serde_json::to_vec(&model).map_err(|e| e.to_string())?;
    let report = verify(spec_bytes, &model_bytes, timeout_ms).await?;
    comparison.diagnostic = report.diagnostic.clone();
    let points = samples(&spec, &model, &report);
    comparison.model = Some(model);
    comparison.report = Some(report);
    let points = match points {
        Ok(points) => points,
        Err(e) => return Ok(comparison.reject(Outcome::InfrastructureError, e)),
    };
    if !points.is_empty() {
        let args: Vec<_> = points.iter().map(|s| s.args.clone()).collect();
        let (build, observations) = match compiler::observe(&base, &candidate, &args).await {
            Ok(data) => data,
            Err(e) => return Ok(comparison.reject(Outcome::InfrastructureError, e)),
        };
        comparison.compiler = Some(build);
        for (sample, observed) in points.into_iter().zip(observations) {
            comparison.replays.push(Replay {
                id: sample.id,
                purpose: sample.purpose,
                inputs: sample.inputs,
                expected: sample.expected,
                observed,
            });
        }
        // A single discrepancy invalidates the translation shared by all claims.
        // The nested model report remains available for investigation.
        if comparison.replays.iter().any(|r| r.observed != r.expected) {
            return Ok(comparison.reject(
                Outcome::InfrastructureError,
                "compiled outputs disagree with the model".into(),
            ));
        }
    }
    let report = comparison.report.as_ref().unwrap();
    for (result, finding) in comparison.results.iter_mut().zip(&report.results) {
        result.outcome = finding.outcome;
        result.reason = finding.reason.clone();
        let required_sample = match finding.outcome {
            Outcome::Proven => Some("feasibility"),
            Outcome::Refuted => Some("violation"),
            _ => None,
        };
        // INVARIANT: never promote a verdict without the corresponding compiled
        // evidence. A proof still depends on the parser, lowering and solver.
        if required_sample.is_some_and(|purpose| {
            !comparison
                .replays
                .iter()
                .any(|r| r.id == result.id && r.purpose == purpose)
        }) {
            result.outcome = Outcome::Unknown;
            result.reason = Some("no compiled confirmation".into());
        }
    }
    Ok(comparison.finish())
}
