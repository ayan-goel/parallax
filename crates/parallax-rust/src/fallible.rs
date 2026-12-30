//! Compare complete, closed Rust wrapper modules with a checked Result output.
//! This diagnostic never promotes a nested model decision to release authority.
mod arithmetic;
mod audit;
pub use audit::{audit, audit_with_trait, Audit};
mod native;
pub(crate) use native::Harness;
mod parse;
mod starter;
pub(crate) use parse::Contract;
pub use starter::{starter, Starter};

use crate::{compiler::ResultBuild, digest};
use parallax_engine::{
    eval::Evaluator,
    ir::{Binding, Model, Specification, Type},
    verify::{verify, Report},
};
use parse::{Interface, Unit};
use serde::Serialize;
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
struct Value {
    ok: bool,
    bits: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<u64>,
}

#[derive(Serialize)]
struct Sample {
    inputs: Vec<u64>,
    expected: [Value; 2],
    observed: Option<[Value; 2]>,
}

#[derive(Serialize)]
struct Context<'a> {
    version: u32,
    target: &'static str,
    release_authority: bool,
    spec_sha256: String,
    base_sha256: String,
    candidate_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    trait_sha256: Option<&'a str>,
    api: &'a Interface,
    model: &'a Model,
    #[serde(skip_serializing_if = "Option::is_none")]
    calls: Option<[&'a [parse::Call]; 2]>,
}

struct Pair {
    spec: Specification,
    model: Model,
    units: [Unit; 2],
    contract: Option<Contract>,
    digests: [String; 3],
}

impl Pair {
    #[cfg(test)]
    fn new(spec: &[u8], base: &[u8], candidate: &[u8]) -> Result<Self, String> {
        Self::load(spec, base, candidate, None)
    }
    fn load(
        spec: &[u8],
        base: &[u8],
        candidate: &[u8],
        trait_file: Option<&[u8]>,
    ) -> Result<Self, String> {
        if spec.len() > 1024 * 1024 {
            return Err("specification exceeds 1 MiB".into());
        }
        let digests = [digest(spec), digest(base), digest(candidate)];
        let spec: Specification = serde_json::from_slice(spec).map_err(|e| e.to_string())?;
        // Fixed output roles keep a zero payload from standing for an error.
        // The first field supplies self. All other names match in source order.
        let mut roles = vec![
            ("base_ok", Type::Bool),
            ("base_bits", Type::U64),
            ("candidate_ok", Type::Bool),
            ("candidate_bits", Type::U64),
        ];
        let typed = spec.outputs.len() == 6;
        if typed {
            roles.insert(2, ("base_error", Type::U64));
            roles.push(("candidate_error", Type::U64));
        }
        if !(1..=16).contains(&spec.inputs.len())
            || spec.inputs.iter().any(|f| f.ty != Type::U64)
            || !spec
                .outputs
                .iter()
                .map(|f| (f.name.as_str(), f.ty))
                .eq(roles)
        {
            return Err("expected 1–16 u64 inputs and base then candidate ok, bits and optional error outputs".into());
        }
        let contract = trait_file
            .map(|source| Contract::read(source, &spec.inputs))
            .transpose()?;
        let units = [
            parse::parse(base, &spec.inputs, contract.as_ref()).map_err(|e| format!("base:{e}"))?,
            parse::parse(candidate, &spec.inputs, contract.as_ref())
                .map_err(|e| format!("candidate:{e}"))?,
        ];
        if units[0].api != units[1].api {
            return Err("wrapper interfaces differ".into());
        }
        if typed != units[0].api.errors.is_some() {
            return Err("custom error types require both explicit error outputs".into());
        }
        let mut bindings = Vec::new();
        for (unit, fields) in units
            .iter()
            .zip(spec.outputs.chunks_exact(if typed { 3 } else { 2 }))
        {
            bindings.push(Binding {
                name: fields[0].name.clone(),
                value: unit.result.ok.clone(),
            });
            bindings.push(Binding {
                name: fields[1].name.clone(),
                value: unit.result.bits.clone(),
            });
            if typed {
                bindings.push(Binding {
                    name: fields[2].name.clone(),
                    value: unit.result.error.clone(),
                });
            }
        }
        let model = Model {
            version: 1,
            bindings,
        };
        Evaluator::new(&spec, &model)?;
        Ok(Self {
            spec,
            model,
            units,
            contract,
            digests,
        })
    }

    fn context(&self) -> Context<'_> {
        let [spec_sha256, base_sha256, candidate_sha256] = self.digests.clone();
        let calls = self.units.each_ref().map(|u| u.calls.as_slice());
        let multi = calls.iter().any(|c| !c.is_empty());
        Context {
            trait_sha256: self.contract.as_ref().map(|c| c.sha256.as_str()),
            version: if self.contract.is_some() {
                4
            } else if self.units[0].api.errors.is_some() {
                3
            } else if multi {
                2
            } else {
                1
            },
            calls: multi.then_some(calls),
            target: "fallible_rust",
            release_authority: false,
            spec_sha256,
            base_sha256,
            candidate_sha256,
            api: &self.units[0].api,
            model: &self.model,
        }
    }

    fn expected(&self, points: &[Vec<String>]) -> Result<Vec<Sample>, String> {
        let eval = Evaluator::new(&self.spec, &self.model)?;
        let mut samples = vec![];
        for args in points {
            let point = eval.ordered(args)?;
            let value = |tag: &str, bits: &str, error: &str| -> Result<Value, String> {
                Ok(Value {
                    error: if self.units[0].api.errors.is_some() {
                        Some(
                            point.outputs[error]
                                .as_ref()
                                .and_then(|s| s.parse().ok())
                                .ok_or("undefined error code")?,
                        )
                    } else {
                        None
                    },
                    ok: point.outputs[tag]
                        .as_ref()
                        .and_then(|s| s.parse().ok())
                        .ok_or("undefined result tag")?,
                    bits: point.outputs[bits]
                        .as_ref()
                        .and_then(|s| s.parse().ok())
                        .ok_or("undefined result payload")?,
                })
            };
            let inputs = args
                .iter()
                .map(|s| s.parse::<u64>().map_err(|e| e.to_string()))
                .collect::<Result<Vec<_>, _>>()?;
            let expected = [
                value("base_ok", "base_bits", "base_error")?,
                value("candidate_ok", "candidate_bits", "candidate_error")?,
            ];
            samples.push(Sample {
                inputs,
                observed: None,
                expected,
            });
        }
        Ok(samples)
    }

    async fn compile(&self, samples: &mut [Sample]) -> Result<ResultBuild, String> {
        let args: Vec<_> = samples.iter().map(|s| s.inputs.clone()).collect();
        let (build, observed) = native::observe(&self.units, &args, self.contract.as_ref()).await?;
        for (s, value) in samples.iter_mut().zip(observed) {
            s.observed = Some(value);
        }
        if samples.iter().any(|s| Some(s.expected) != s.observed) {
            return Err("compiled results contradict the model".into());
        }
        Ok(build)
    }
}

#[derive(Serialize)]
pub struct Check {
    #[serde(flatten)]
    context: serde_json::Value,
    verification: Report,
    compiler: Option<ResultBuild>,
    samples: Vec<Sample>,
    diagnostic: Option<String>,
    pub exit_code: u8,
}

/// Verify both revisions under one supplied policy. Compiled observations
/// cover every conclusive assignment, including feasible guards.
pub async fn compare(
    spec: &[u8],
    base: &[u8],
    candidate: &[u8],
    timeout: u64,
) -> Result<Check, String> {
    compare_with_trait(spec, base, candidate, None, timeout).await
}

/// Bind both implementations to a caller-selected, declaration-only trait.
/// The optional file is part of the comparison identity and compiled separately.
pub async fn compare_with_trait(
    spec: &[u8],
    base: &[u8],
    candidate: &[u8],
    trait_file: Option<&[u8]>,
    timeout: u64,
) -> Result<Check, String> {
    let pair = Pair::load(spec, base, candidate, trait_file)?;
    let bytes = serde_json::to_vec(&pair.model).map_err(|e| e.to_string())?;
    let verification = verify(spec, &bytes, timeout).await?;
    let mut result = Check {
        context: json!(pair.context()),
        exit_code: verification.exit_code,
        verification,
        compiler: None,
        samples: vec![],
        diagnostic: None,
    };
    if result.exit_code <= 1 {
        let mut points = Vec::new();
        for row in &result.verification.results {
            for query in &row.queries {
                if let Some(p) = &query.assignment {
                    points.push(p.clone())
                }
            }
        }
        result.samples = pair.expected(&points)?;
        match pair.compile(&mut result.samples).await {
            Ok(build) => result.compiler = Some(build),
            Err(e) => {
                result.exit_code = 3;
                result.diagnostic = Some(e);
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests;
