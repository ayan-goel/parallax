//! Compare two specifications on shared inputs and arbitrary shared observations.

use std::collections::BTreeSet;

use crate::compile::compile;
use crate::ir::{Binding, Expr, Field, Goal, Model, Node, Op, Program, Specification, Type};
use crate::smt;

pub(super) struct Side {
    pub spec: Specification,
    pub program: Program,
}

pub(super) struct Pair {
    pub before: Side,
    pub after: Side,
    pub prefix: String,
    pub order: Vec<String>,
    pub input_count: usize,
    pub revised_goals: Vec<Goal>,
}

fn zero(ty: Type) -> Expr {
    match ty {
        Type::Bool => Expr::Bool(false),
        Type::U64 => Expr::U64(0),
        Type::U128 => Expr::Wide(Box::new(Expr::U64(0))),
    }
}

pub(super) fn validate(spec: &Specification) -> Result<(), String> {
    // Validate before allocating hidden inputs. Otherwise an unbound reference
    // could address an internal output parameter and bypass guard isolation.
    let bindings = spec
        .outputs
        .iter()
        .map(|f| Binding {
            name: f.name.clone(),
            value: zero(f.ty),
        })
        .collect();
    compile(
        spec,
        &Model {
            version: 1,
            bindings,
        },
    )
    .map(|_| ())
}

fn symbolic(mut spec: Specification, names: &[String]) -> Result<Side, String> {
    let mut bindings = Vec::new();
    for (field, pair) in spec.outputs.iter().zip(names.chunks_exact(2)) {
        let [present, value] = [pair[0].clone(), pair[1].clone()];
        spec.inputs.push(Field {
            name: present.clone(),
            ty: Type::Bool,
        });
        spec.inputs.push(Field {
            name: value.clone(),
            ty: field.ty,
        });
        // An undefined observation can itself distinguish two contracts, e.g.
        // removing a definedness check. Represent it with a checked invalid term.
        let invalid = Expr::Div(Box::new(Expr::U64(0)), 0);
        let absent = match field.ty {
            Type::Bool => Expr::Eq(Box::new(invalid), Box::new(Expr::U64(0))),
            Type::U64 => invalid,
            Type::U128 => Expr::Wide(Box::new(invalid)),
        };
        bindings.push(Binding {
            name: field.name.clone(),
            value: Expr::If(
                Box::new(Expr::Ref(present)),
                Box::new(Expr::Ref(value)),
                Box::new(absent),
            ),
        });
    }
    let program = compile(
        &spec,
        &Model {
            version: 1,
            bindings,
        },
    )?;
    Ok(Side { spec, program })
}

impl Pair {
    pub fn build(old: Specification, new: Specification) -> Result<Self, String> {
        let occupied: BTreeSet<_> = [&old, &new]
            .into_iter()
            .flat_map(|s| {
                s.inputs
                    .iter()
                    .chain(&s.outputs)
                    .map(|f| f.name.as_str())
                    .chain(s.definitions.iter().map(|d| d.name.as_str()))
            })
            .collect();
        let names: Vec<_> = (0..)
            .map(|i| format!("_review_{i}"))
            .filter(|n| !occupied.contains(n.as_str()))
            .take(2 * old.outputs.len())
            .collect();
        let mut order: Vec<_> = old
            .inputs
            .iter()
            .map(|f| format!("input.{}", f.name))
            .collect();
        let input_count = order.len();
        for f in &old.outputs {
            order.push(format!("output.{}.defined", f.name));
            order.push(format!("output.{}.value", f.name));
        }
        let before = symbolic(old, &names)?;
        let after = symbolic(new, &names)?;

        // The compiler emits inputs first in declaration order. Share only that
        // prefix, keeping every helper and check private to its revision.
        let shared = order.len();
        for p in [&before.program, &after.program] {
            if !(0..shared).all(|i| matches!(p.nodes[i].op,Op::Input(j) if j == i)) {
                return Err("expected a common input prefix".into());
            }
        }
        let offset = before.program.nodes.len() - shared;
        let map = |id| if id < shared { id } else { id + offset };
        let mut nodes = before.program.nodes.clone();
        for node in &after.program.nodes[shared..] {
            nodes.push(Node {
                ty: node.ty,
                op: remap(node.op, map),
            });
        }
        let revised_goals = after
            .program
            .goals
            .iter()
            .map(|g| Goal {
                when: map(g.when),
                assertion: map(g.assertion),
            })
            .collect();
        let prefix = smt::encode(&Program {
            nodes,
            outputs: vec![],
            goals: vec![],
        });
        Ok(Self {
            before,
            after,
            prefix,
            order,
            input_count,
            revised_goals,
        })
    }
}

fn remap(op: Op, id: impl Fn(usize) -> usize) -> Op {
    use Op::*;
    match op {
        Input(_) | Bool(_) | U64(_) => op,
        Wide(a) => Wide(id(a)),
        Narrow(a) => Narrow(id(a)),
        Defined(a) => Defined(id(a)),
        Not(a) => Not(id(a)),
        And(a, b) => And(id(a), id(b)),
        Or(a, b) => Or(id(a), id(b)),
        Eq(a, b) => Eq(id(a), id(b)),
        Lt(a, b) => Lt(id(a), id(b)),
        Le(a, b) => Le(id(a), id(b)),
        Add(a, b) => Add(id(a), id(b)),
        Sub(a, b) => Sub(id(a), id(b)),
        Mul(a, k) => Mul(id(a), k),
        Div(a, k) => Div(id(a), k),
        If(a, b, c) => If(id(a), id(b), id(c)),
    }
}
