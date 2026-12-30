//! Concrete, checked Rust arithmetic for witness replay. This path never calls Z3.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::compile::compile;
use crate::ir::{Id, Model, Node, Op, Program, Specification, Type};

#[derive(Clone, Copy, PartialEq)]
enum Value {
    Bool(bool),
    Number(u128),
}

impl Value {
    fn parse(text: &str, ty: Type) -> Option<Self> {
        match ty {
            Type::Bool => text.parse().ok().map(Self::Bool),
            _ if text.bytes().all(|b| b.is_ascii_digit()) => text
                .parse::<u128>()
                .ok()
                .filter(|v| *v <= ty.max())
                .map(Self::Number),
            _ => None,
        }
    }

    fn display(self) -> String {
        match self {
            Self::Bool(b) => b.to_string(),
            Self::Number(n) => n.to_string(),
        }
    }

    fn boolean(self) -> Option<bool> {
        if let Self::Bool(b) = self {
            Some(b)
        } else {
            None
        }
    }

    fn number(self) -> Option<u128> {
        if let Self::Number(n) = self {
            Some(n)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Evaluation {
    pub inputs: BTreeMap<String, String>,
    /// Decimal strings round-trip u128 values through JSON clients. Null means arithmetic failed.
    pub outputs: BTreeMap<String, Option<String>>,
    pub checks: BTreeMap<String, Observation>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Observation {
    pub when: Option<bool>,
    pub assertion: Option<bool>,
}

/// Evaluate a single assignment. Successful execution is never a universal proof.
pub fn evaluate(
    spec: &Specification,
    model: &Model,
    inputs: &BTreeMap<String, String>,
) -> Result<Evaluation, String> {
    // Preserve input diagnostics before compilation on the one-shot path.
    let values = assignment(spec, inputs)?;
    replay(spec, &compile(spec, model)?, &values)
}

/// One validated model and its fixed specification. The program is reused,
/// but inputs and intermediate values are independent on every call.
pub struct Evaluator<'a> {
    spec: &'a Specification,
    program: Program,
}

impl<'a> Evaluator<'a> {
    /// Validate and compile once for a batch of concrete assignments.
    pub fn new(spec: &'a Specification, model: &Model) -> Result<Self, String> {
        Ok(Self {
            spec,
            program: compile(spec, model)?,
        })
    }

    /// Evaluate exactly the declared set of named inputs.
    pub fn evaluate(&self, inputs: &BTreeMap<String, String>) -> Result<Evaluation, String> {
        self.ordered(&assignment(self.spec, inputs)?)
    }

    /// Require one value per input in the original declaration order.
    pub fn ordered(&self, values: &[String]) -> Result<Evaluation, String> {
        replay(self.spec, &self.program, values)
    }

    /// The input and output declarations used to compile this program.
    pub fn specification(&self) -> &Specification {
        self.spec
    }
}

fn assignment(
    spec: &Specification,
    inputs: &BTreeMap<String, String>,
) -> Result<Vec<String>, String> {
    if inputs.len() != spec.inputs.len() {
        return Err("supply exactly the declared inputs".into());
    }
    spec.inputs
        .iter()
        .map(|f| {
            inputs
                .get(&f.name)
                .cloned()
                .ok_or_else(|| format!("missing input '{}'", f.name))
        })
        .collect()
}

pub(crate) fn replay(
    spec: &Specification,
    program: &Program,
    assignment: &[String],
) -> Result<Evaluation, String> {
    if assignment.len() != spec.inputs.len() {
        return Err("witness has wrong arity".into());
    }
    let mut inputs = BTreeMap::new();
    let mut parsed = Vec::new();
    for (field, text) in spec.inputs.iter().zip(assignment) {
        let value = Value::parse(text, field.ty)
            .ok_or_else(|| format!("invalid {:?} input '{}'", field.ty, field.name))?;
        parsed.push(value);
        inputs.insert(field.name.clone(), value.display());
    }

    let mut values = Vec::with_capacity(program.nodes.len());
    for node in &program.nodes {
        values.push(step(*node, &values, &parsed));
    }
    let outputs = spec
        .outputs
        .iter()
        .zip(&program.outputs)
        .map(|(f, id)| (f.name.clone(), values[*id].map(Value::display)))
        .collect();
    let checks = spec
        .requirements
        .iter()
        .zip(&program.goals)
        .map(|(r, g)| {
            let when = values[g.when].and_then(Value::boolean);
            let assertion = values[g.assertion].and_then(Value::boolean);
            (r.id.clone(), Observation { when, assertion })
        })
        .collect();
    Ok(Evaluation {
        inputs,
        outputs,
        checks,
    })
}

fn step(node: Node, values: &[Option<Value>], inputs: &[Value]) -> Option<Value> {
    use Value::{Bool, Number};
    let num = |i: Id| values[i]?.number();
    let flag = |i: Id| values[i]?.boolean();
    // Enforce the width at each operation. Delaying this until the final output
    // would hide intermediate overflow followed by division or widening.
    let checked = |n: u128| (n <= node.ty.max()).then_some(Number(n));
    match node.op {
        Op::Input(i) => Some(inputs[i]),
        Op::Bool(v) => Some(Bool(v)),
        Op::U64(v) => Some(Number(v.into())),
        Op::Wide(a) => values[a],
        Op::Narrow(a) => checked(num(a)?),
        Op::Defined(a) => Some(Bool(values[a].is_some())),
        Op::Not(a) => Some(Bool(!flag(a)?)),
        // Both operands must be defined. Only If can mask an invalid branch.
        Op::And(a, b) => Some(Bool(flag(a)? & flag(b)?)),
        Op::Or(a, b) => Some(Bool(flag(a)? | flag(b)?)),
        Op::Eq(a, b) => Some(Bool(values[a]? == values[b]?)),
        Op::Lt(a, b) => Some(Bool(num(a)? < num(b)?)),
        Op::Le(a, b) => Some(Bool(num(a)? <= num(b)?)),
        Op::Add(a, b) => checked(num(a)?.checked_add(num(b)?)?),
        Op::Sub(a, b) => checked(num(a)?.checked_sub(num(b)?)?),
        Op::Mul(a, k) => checked(num(a)?.checked_mul(k.into())?),
        Op::Div(a, k) => checked(num(a)?.checked_div(k.into())?),
        Op::If(c, a, b) => values[if flag(c)? { a } else { b }],
    }
}

#[cfg(test)]
mod tests;
