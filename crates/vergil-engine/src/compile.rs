//! Resolve symbols and validate signatures before any solver is started.

use std::collections::{BTreeMap, BTreeSet};

use crate::ir::{Binding, Expr, Goal, Id, Model, Node, Op, Program, Specification, Type};

/// Keep the initial proof budget finite even for models with many independent checks.
const MAX_REQUIREMENTS: usize = 128;
const MAX_NODES: usize = 4096;

#[derive(Default)]
struct Compiler {
    symbols: BTreeMap<String, Id>,
    nodes: Vec<Node>,
}

pub(crate) fn compile(spec: &Specification, model: &Model) -> Result<Program, String> {
    if spec.version != 1 || model.version != 1 {
        return Err("only specification and model version 1 are supported".into());
    }
    if spec.scope.trim().is_empty() || spec.inputs.is_empty() || spec.outputs.is_empty() {
        return Err("declare a scope, at least one input and at least one output".into());
    }
    if spec.requirements.len() > MAX_REQUIREMENTS {
        return Err(format!(
            "maximum {MAX_REQUIREMENTS} requirements per specification"
        ));
    }

    let mut c = Compiler::default();
    for (index, field) in spec.inputs.iter().enumerate() {
        let id = c.push(field.ty, Op::Input(index))?;
        c.bind(&field.name, id)?;
    }

    // INVARIANT: the implementation cannot supply or shadow a reference rule.
    // Only declared outputs cross from the model namespace into the specification.
    let inputs = c.symbols.clone();
    c.bind_all(&model.bindings, "model.bindings")?;
    let implementation = std::mem::replace(&mut c.symbols, inputs);
    c.bind_all(&spec.definitions, "spec.definitions")?;
    // Bind guards before importing any outputs. Otherwise a candidate could
    // change the region on which the reviewer expected preservation.
    let guards = spec
        .requirements
        .iter()
        .map(|r| {
            c.boolean(&r.when)
                .map_err(|e| format!("{}.when: {e}", r.id))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut outputs = Vec::new();
    for field in &spec.outputs {
        let id = *implementation
            .get(&field.name)
            .ok_or_else(|| format!("model is missing output '{}'", field.name))?;
        c.expect(id, field.ty)
            .map_err(|e| format!("output '{}': {e}", field.name))?;
        c.bind(&field.name, id)?;
        outputs.push(id);
    }

    let mut seen = BTreeSet::new();
    let mut goals = Vec::new();
    for (index, requirement) in spec.requirements.iter().enumerate() {
        let name = &requirement.id;
        if !identifier(name) || !seen.insert(name) {
            return Err(format!(
                "requirements[{index}]: invalid or duplicate id '{name}'"
            ));
        }
        if requirement.revision == 0 || requirement.description.trim().is_empty() {
            return Err(format!(
                "{name}: expected a positive revision and description"
            ));
        }
        let when = guards[index];
        let assertion = c
            .boolean(&requirement.assert)
            .map_err(|e| format!("{name}.assert: {e}"))?;
        goals.push(Goal { when, assertion });
    }
    Ok(Program {
        nodes: c.nodes,
        outputs,
        goals,
    })
}

fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

impl Compiler {
    fn bind(&mut self, name: &str, id: Id) -> Result<(), String> {
        if !identifier(name) || self.symbols.insert(name.to_owned(), id).is_some() {
            return Err(format!("invalid or duplicate name '{name}'"));
        }
        Ok(())
    }

    fn bind_all(&mut self, bindings: &[Binding], location: &str) -> Result<(), String> {
        for (i, b) in bindings.iter().enumerate() {
            let id = self
                .lower(&b.value)
                .map_err(|e| format!("{location}[{i}] '{}': {e}", b.name))?;
            self.bind(&b.name, id)
                .map_err(|e| format!("{location}[{i}]: {e}"))?;
        }
        Ok(())
    }

    fn push(&mut self, ty: Type, op: Op) -> Result<Id, String> {
        if self.nodes.len() >= MAX_NODES {
            return Err(format!("model and specification exceed {MAX_NODES} nodes"));
        }
        let id = self.nodes.len();
        self.nodes.push(Node { ty, op });
        Ok(id)
    }

    fn expect(&self, id: Id, expected: Type) -> Result<Id, String> {
        let actual = self.nodes[id].ty;
        if actual != expected {
            return Err(format!("expected {expected:?}, found {actual:?}"));
        }
        Ok(id)
    }

    fn typed(&mut self, expr: &Expr, ty: Type) -> Result<Id, String> {
        let id = self.lower(expr)?;
        self.expect(id, ty)
    }

    fn boolean(&mut self, expr: &Expr) -> Result<Id, String> {
        self.typed(expr, Type::Bool)
    }

    fn number(&mut self, expr: &Expr) -> Result<(Id, Type), String> {
        let id = self.lower(expr)?;
        let ty = self.nodes[id].ty;
        if ty == Type::Bool {
            return Err("expected unsigned integer, found Bool".into());
        }
        Ok((id, ty))
    }

    fn lower(&mut self, expr: &Expr) -> Result<Id, String> {
        use Type::*;
        let (ty, op) = match expr {
            Expr::Ref(name) => {
                return self
                    .symbols
                    .get(name)
                    .copied()
                    .ok_or_else(|| format!("unknown or forward reference '{name}'"))
            }
            Expr::Bool(value) => (Bool, Op::Bool(*value)),
            Expr::U64(value) => (U64, Op::U64(*value)),
            Expr::Wide(x) => (U128, Op::Wide(self.typed(x, U64)?)),
            Expr::Narrow(x) => (U64, Op::Narrow(self.typed(x, U128)?)),
            Expr::Defined(x) => (Bool, Op::Defined(self.lower(x)?)),
            Expr::Not(x) => (Bool, Op::Not(self.boolean(x)?)),
            Expr::And(x, y) => (Bool, Op::And(self.boolean(x)?, self.boolean(y)?)),
            Expr::Or(x, y) => (Bool, Op::Or(self.boolean(x)?, self.boolean(y)?)),
            Expr::Eq(x, y) => {
                let a = self.lower(x)?;
                (Bool, Op::Eq(a, self.typed(y, self.nodes[a].ty)?))
            }
            Expr::Add(x, y) | Expr::Sub(x, y) | Expr::Lt(x, y) | Expr::Le(x, y) => {
                let (a, ty) = self.number(x)?;
                let b = self.typed(y, ty)?;
                match expr {
                    Expr::Add(..) => (ty, Op::Add(a, b)),
                    Expr::Sub(..) => (ty, Op::Sub(a, b)),
                    Expr::Lt(..) => (Bool, Op::Lt(a, b)),
                    _ => (Bool, Op::Le(a, b)),
                }
            }
            Expr::Mul(x, factor) => {
                let (a, ty) = self.number(x)?;
                (ty, Op::Mul(a, *factor))
            }
            Expr::Div(x, divisor) => {
                let (a, ty) = self.number(x)?;
                (ty, Op::Div(a, *divisor))
            }
            Expr::If(cond, x, y) => {
                let test = self.boolean(cond)?;
                let a = self.lower(x)?;
                let ty = self.nodes[a].ty;
                (ty, Op::If(test, a, self.typed(y, ty)?))
            }
        };
        self.push(ty, op)
    }
}

#[cfg(test)]
mod tests;
