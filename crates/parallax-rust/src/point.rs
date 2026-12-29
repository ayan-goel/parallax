//! Concrete source replay is intentionally independent of solver availability.

use std::collections::BTreeMap;

use crate::{compiler, Build, Comparison, Source};
use parallax_engine::{
    eval::{evaluate, Evaluation},
    ir::Specification,
};
use serde::Serialize;

#[derive(Serialize)]
pub struct Point {
    pub version: u32,
    pub target: &'static str,
    pub spec_sha256: String,
    pub base: Source,
    pub candidate: Source,
    pub compiler: Build,
    pub evaluation: Evaluation,
    pub observed: [String; 2],
}

/// Compare a single assignment with the same restricted, compiled functions.
/// Successful execution can demonstrate a violation but cannot issue a proof.
pub async fn replay(
    spec_bytes: &[u8],
    base: &[u8],
    candidate: &[u8],
    inputs: &BTreeMap<String, String>,
) -> Result<Point, String> {
    let spec: Specification = serde_json::from_slice(spec_bytes).map_err(|e| e.to_string())?;
    let mut comparison = Comparison::new(&spec, spec_bytes, base, candidate);
    let (base, candidate, model) = comparison.lower(&spec, base, candidate)?;
    let evaluation = evaluate(&spec, &model, inputs)?;
    // Only checked and normalized values may be embedded as literals in the harness.
    let args = spec
        .inputs
        .iter()
        .map(|f| evaluation.inputs[&f.name].clone())
        .collect();
    let (compiler, values) = compiler::observe(&base, &candidate, &[args]).await?;
    let observed = values[0].map(|v| v.to_string());
    for (field, actual) in spec.outputs.iter().zip(&observed) {
        if evaluation.outputs[&field.name].as_ref() != Some(actual) {
            return Err("compiled outputs disagree with the model".into());
        }
    }
    Ok(Point {
        version: 1,
        target: "compiled_point",
        spec_sha256: comparison.spec_sha256,
        base: comparison.base,
        candidate: comparison.candidate,
        compiler,
        evaluation,
        observed,
    })
}
