//! Compare a selected graph implementation with one allowlisted Rust function.
//! The graph still needs independent site and caller checks.
pub mod evidence;

use parallax_engine::{
    composition::graph::interface,
    eval::evaluate,
    ir::{Binding, Expr, Field, Model, Requirement, Specification, Type},
    policy::{Decision, Outcome},
    verify::{verify, Report},
};
use serde::Serialize;
use std::collections::BTreeMap;

use crate::{compiler, digest, parse, Build, Unit, FRONTEND};

const METHOD_FRONTEND: &str = concat!(env!("CARGO_PKG_VERSION"), "+methods.1");
const RETURN: &str = "__pg_source";
const CORRESPONDENCE: &str = "__pg_correspondence";

#[derive(Debug, Serialize)]
pub struct Observation {
    pub id: String,
    pub purpose: &'static str,
    pub inputs: BTreeMap<String, String>,
    pub modeled: Option<String>,
    pub interpreted: String,
    pub compiled: String,
}

#[derive(Debug, Serialize)]
pub struct Check {
    pub target: &'static str,
    pub version: u32,
    pub release_authority: bool,
    pub graph_sha256: String,
    pub source_sha256: String,
    pub frontend_version: &'static str,
    pub site: String,
    pub contract: Option<String>,
    pub contract_sha256: Option<String>,
    pub implementation_sha256: Option<String>,
    pub report: Option<Report>,
    pub compiler: Option<Build>,
    pub observations: Vec<Observation>,
    pub exit_code: u8,
    pub diagnostic: Option<String>,
}

struct Problem {
    spec: Specification,
    model: Model,
    unit: Unit,
}

impl Check {
    fn new(graph: &[u8], site: &str, source: &[u8]) -> Self {
        Self {
            target: "rust_helper",
            version: 1,
            release_authority: false,
            graph_sha256: digest(graph),
            source_sha256: digest(source),
            frontend_version: FRONTEND,
            site: site.into(),
            contract: None,
            contract_sha256: None,
            implementation_sha256: None,
            report: None,
            compiler: None,
            observations: vec![],
            exit_code: 2,
            diagnostic: None,
        }
    }

    fn prepare(&mut self, graph: &[u8], source: &[u8]) -> Result<Problem, String> {
        let selected = interface::helper(graph, &self.site)?;
        self.contract_sha256 = Some(selected.contract_sha256);
        self.implementation_sha256 = Some(selected.implementation_sha256);
        let mut spec = selected.specification;
        let mut model = selected.implementation;
        let req = &spec.requirements[0];
        self.contract = Some(req.id.clone());
        if !(1..=16).contains(&spec.inputs.len()) || spec.outputs[0].ty != Type::U64 {
            return Err("expected 1 to 16 parameters and a u64 result".into());
        }
        // Infer the grammar from the supplied source even during an audit.
        // A saved tag cannot opt an ordinary function into a different parser.
        let function = match parse::translate(source, &spec.inputs) {
            Ok(function) => function,
            Err(original) => {
                let function = parse::translate_with(source, &spec.inputs, parse::Grammar::Method)
                    .map_err(|_| original)?;
                self.frontend_version = METHOD_FRONTEND;
                function
            }
        };
        if function.name != req.id {
            return Err("expected the graph contract ID as the function name".into());
        }
        // The graph validator reserves __pg_ and type-checks the original
        // contract in isolation. A helper cannot capture our extra observation.
        spec.requirements.push(Requirement {
            id: CORRESPONDENCE.into(),
            revision: req.revision,
            description: "The restricted Rust result equals the modeled result on admitted inputs."
                .into(),
            required: true,
            approved: false,
            when: req.when.clone(),
            assert: Expr::Eq(
                Box::new(Expr::Ref(spec.outputs[0].name.clone())),
                Box::new(Expr::Ref(RETURN.into())),
            ),
        });
        spec.outputs.push(Field {
            name: RETURN.into(),
            ty: Type::U64,
        });
        model.bindings.push(Binding {
            name: RETURN.into(),
            value: function.value,
        });
        Ok(Problem {
            spec,
            model,
            unit: Unit {
                name: function.name,
                tokens: function.tokens,
            },
        })
    }

    fn reject(mut self, code: u8, reason: impl Into<String>) -> Self {
        self.exit_code = code;
        self.diagnostic = Some(reason.into());
        self
    }
}

impl Problem {
    fn sample(
        &self,
        id: &str,
        purpose: &'static str,
        assignment: &[String],
    ) -> Result<(Vec<String>, Observation), String> {
        if assignment.len() != self.spec.inputs.len() {
            return Err("wrong helper assignment length".into());
        }
        let args = self
            .spec
            .inputs
            .iter()
            .map(|f| f.name.clone())
            .zip(assignment.iter().cloned())
            .collect();
        let evaluated = evaluate(&self.spec, &self.model, &args)?;
        // Only canonical decimal and Boolean strings enter the harness,
        // even if the solver used a different textual representation.
        let inputs = self
            .spec
            .inputs
            .iter()
            .map(|field| evaluated.inputs[&field.name].clone())
            .collect();
        let point = Observation {
            id: id.to_owned(),
            purpose,
            inputs: evaluated.inputs,
            modeled: evaluated.outputs[&self.spec.outputs[0].name].clone(),
            interpreted: evaluated.outputs[RETURN]
                .clone()
                .ok_or("undefined restricted result")?,
            compiled: String::new(),
        };
        Ok((inputs, point))
    }

    fn collect(&self, report: &Report) -> Result<(Vec<Vec<String>>, Vec<Observation>), String> {
        let mut inputs = Vec::new();
        let mut points = Vec::new();
        for finding in &report.results {
            for query in &finding.queries {
                if let Some(assignment) = &query.assignment {
                    let (args, point) =
                        self.sample(&finding.requirement.id, query.purpose, assignment)?;
                    inputs.push(args);
                    points.push(point);
                }
            }
        }
        Ok((inputs, points))
    }
}

fn classify(approved: bool, refuted: bool) -> (u8, Option<String>) {
    if !approved {
        return (2, Some("contract is unapproved".into()));
    }
    // Matching an incorrect modeled body still fails the contract. Neither
    // result grants release credit to the unapproved generated equality.
    (u8::from(refuted), None)
}

/// Check a single function under its graph precondition. A passing diagnostic
/// does not approve the generated equality or establish the caller's behavior.
pub async fn check(graph: &[u8], site: &str, source: &[u8], timeout_ms: u64) -> Check {
    let mut result = Check::new(graph, site, source);
    let problem = match result.prepare(graph, source) {
        Ok(p) => p,
        Err(reason) => return result.reject(2, reason),
    };
    let spec = serde_json::to_vec(&problem.spec).expect("typed helper specification");
    let model = serde_json::to_vec(&problem.model).expect("typed helper model");
    if spec.len() > 1024 * 1024 || model.len() > 1024 * 1024 {
        return result.reject(2, "generated helper inputs exceed 1 MiB");
    }
    let report = match verify(&spec, &model, timeout_ms).await {
        Ok(report) => report,
        Err(e) => return result.reject(2, e),
    };
    let report = result.report.insert(report);
    if report.decision == Decision::Error {
        return result.reject(3, "helper verification failed to execute");
    }
    if report.results.len() != 2
        || !report
            .results
            .iter()
            .all(|f| matches!(f.outcome, Outcome::Proven | Outcome::Refuted))
    {
        return result.reject(2, "inconclusive helper obligations");
    }
    let (inputs, mut observations) = match problem.collect(report) {
        Ok(points) => points,
        Err(reason) => return result.reject(3, reason),
    };
    for finding in &report.results {
        let purpose = if finding.outcome == Outcome::Proven {
            "feasibility"
        } else {
            "violation"
        };
        if !observations
            .iter()
            .any(|s| s.id == finding.requirement.id && s.purpose == purpose)
        {
            return result.reject(2, "missing compiled assignment");
        }
    }
    let (build, values) = match compiler::observe_helper(&problem.unit, &inputs).await {
        Ok(batch) => batch,
        Err(reason) => return result.reject(3, reason),
    };
    for (point, value) in observations.iter_mut().zip(values) {
        point.compiled = value.to_string();
    }
    result.compiler = Some(build);
    result.observations = observations;
    if result
        .observations
        .iter()
        .any(|point| point.interpreted != point.compiled)
    {
        return result.reject(3, "compiled helper disagrees with translation");
    }
    (result.exit_code, result.diagnostic) = classify(
        report.results[0].requirement.approved,
        report.results.iter().any(|f| f.outcome == Outcome::Refuted),
    );
    result
}
