//! Relate a single assignment to physical threshold and scale observations.
use std::collections::BTreeMap;

use parallax_engine::{
    eval::evaluate,
    ir::{Binding, Expr, Field, Model, Specification, Type},
};
use serde::Serialize;

use super::{inspect_with_spans, Inspection, SpannedInspection};

#[derive(Debug, Serialize)]
pub struct PointInspection {
    #[serde(flatten)]
    pub source: SpannedInspection,
    pub point: Path,
}

/// Each result has the same index as in the static threshold list. None
/// means the comparison was skipped. The output is interpreted, not compiled.
#[derive(Debug, Serialize)]
pub struct Path {
    pub inputs: BTreeMap<String, String>,
    pub output: String,
    pub threshold_results: Vec<Option<bool>>,
    pub scale_index: Option<usize>,
}

/// Inspect one restricted function at typed inputs, without a compiler, Z3
/// or provider. The input signature is the only part of the manifest used.
pub fn inspect_at(
    spec: &[u8],
    source: &[u8],
    inputs: &BTreeMap<String, String>,
) -> Result<PointInspection, String> {
    let mut source = inspect_with_spans(spec, source)?;
    let facts = &source.inspection;
    // Use the ordinary checked interpreter for canonical inputs and the actual
    // return value. A private output avoids binding any policy observation.
    let mut name = String::from("__inspection");
    while facts.inputs.iter().any(|field| field.name == name) {
        name.push('_');
    }
    let signature = Specification {
        version: 1,
        scope: "Single restricted Rust expression".into(),
        inputs: facts.inputs.clone(),
        outputs: vec![Field {
            name: name.clone(),
            ty: Type::U64,
        }],
        definitions: vec![],
        requirements: vec![],
    };
    let model = Model {
        version: 1,
        bindings: vec![Binding {
            name: name.clone(),
            value: facts.return_expression.clone(),
        }],
    };
    let evaluation = evaluate(&signature, &model, inputs)?;
    let output = evaluation.outputs[&name]
        .clone()
        .ok_or("undefined restricted Rust result")?;
    let mut path = Trace {
        facts,
        inputs: &evaluation.inputs,
        thresholds: vec![],
        scale: None,
        products: 0,
    };
    let chosen = path.return_value(&facts.return_expression, true)?;
    if chosen.map(|v| v.to_string()).as_ref() != Some(&output)
        || path.thresholds.len() != facts.thresholds.len()
        || path.products != facts.scales.len()
    {
        return Err("inspection path disagrees with translation".into());
    }
    let point = Path {
        output,
        threshold_results: path.thresholds,
        scale_index: path.scale,
        inputs: evaluation.inputs,
    };
    source.inspection.version = 3;
    Ok(PointInspection { source, point })
}

struct Trace<'a> {
    facts: &'a Inspection,
    inputs: &'a BTreeMap<String, String>,
    thresholds: Vec<Option<bool>>,
    scale: Option<usize>,
    products: usize,
}

impl Trace<'_> {
    fn number(&self, name: &str) -> Result<u64, String> {
        self.inputs
            .get(name)
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| "expected numeric input".into())
    }

    // Visit the full tree in inspection order to keep repeated and skipped
    // comparisons aligned. Only the selected branch contributes a value.
    fn condition(&mut self, expr: &Expr, active: bool) -> Result<Option<bool>, String> {
        match expr {
            Expr::If(test, yes, no) => {
                let left = self.condition(test, active)?;
                let yes = self.condition(yes, left == Some(true))?;
                let no = self.condition(no, left == Some(false))?;
                Ok(yes.or(no))
            }
            Expr::Bool(value) => Ok(active.then_some(*value)),
            Expr::Ref(name) => {
                if active {
                    self.inputs
                        .get(name)
                        .and_then(|s| s.parse::<bool>().ok())
                        .map(Some)
                        .ok_or_else(|| "expected Boolean input".into())
                } else {
                    Ok(None)
                }
            }
            Expr::Not(flag) if matches!(flag.as_ref(), Expr::Ref(_)) => {
                Ok(self.condition(flag, active)?.map(|v| !v))
            }
            _ => {
                let (name, op, limit) = super::comparison(expr).ok_or("unknown comparison")?;
                let fact = self
                    .facts
                    .thresholds
                    .get(self.thresholds.len())
                    .ok_or("missing threshold")?;
                if (name, op, limit) != (fact.input.as_str(), fact.operator, fact.value) {
                    return Err("threshold order changed".into());
                }
                let value = if active {
                    let n = self.number(name)?;
                    Some(match op {
                        ">" => n > limit,
                        ">=" => n >= limit,
                        "<" => n < limit,
                        "<=" => n <= limit,
                        "==" => n == limit,
                        "!=" => n != limit,
                        _ => return Err("unsupported comparison".into()),
                    })
                } else {
                    None
                };
                self.thresholds.push(value);
                Ok(value)
            }
        }
    }

    fn return_value(&mut self, expr: &Expr, active: bool) -> Result<Option<u64>, String> {
        match expr {
            Expr::If(test, yes, no) => {
                let condition = self.condition(test, active)?;
                let yes = self.return_value(yes, condition == Some(true))?;
                let no = self.return_value(no, condition == Some(false))?;
                Ok(yes.or(no))
            }
            Expr::U64(n) => Ok(active.then_some(*n)),
            Expr::Ref(name) => active.then(|| self.number(name)).transpose(),
            Expr::Narrow(_) => {
                // A single product with a local factor has two scale records.
                // Select the factor used, not just the product's physical span.
                let index = self.products;
                self.products += 1;
                if !active {
                    return Ok(None);
                }
                self.scale = Some(index);
                let scale = self.facts.scales.get(index).ok_or("missing scale")?;
                let product = u128::from(self.number(&scale.input)?) * u128::from(scale.factor);
                let output = product
                    .checked_div(u128::from(scale.divisor))
                    .ok_or("undefined scale")?;
                Ok(Some(u64::try_from(output).map_err(|_| "lossy scale")?))
            }
            _ => Err("unexpected restricted return expression".into()),
        }
    }
}
