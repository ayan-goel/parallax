//! Lower typed, acyclic models to quantifier-free linear integer arithmetic.

use crate::ir::{Id, Node, Op, Program, Type};
use std::fmt::Write;

/// Emit shared declarations and definitions. The caller adds a goal and
/// check-sat so feasibility and violation queries use identical semantics.
pub(crate) fn encode(program: &Program) -> String {
    let mut out = String::from("(set-logic QF_LIA)\n");
    for (id, &node) in program.nodes.iter().enumerate() {
        let sort = match node.ty {
            Type::Bool => "Bool",
            Type::U64 | Type::U128 => "Int",
        };
        // Only internal indices reach SMT identifiers. Source names remain
        // in the manifest so they cannot change the generated commands.
        if let Op::Input(index) = node.op {
            writeln!(out, "(declare-const i{index} {sort})").unwrap();
            if node.ty != Type::Bool {
                writeln!(out, "(assert {})", range(&format!("i{index}"), node.ty)).unwrap();
            }
        }

        // Equations preserve shared subexpressions without macro expansion.
        // INVARIANT: invalid intermediate values never restrict the input domain.
        // Their validity bit must stay observable as part of the proof obligation.
        let (value, valid) = definition(id, node);
        writeln!(out, "(declare-const v{id} {sort})").unwrap();
        writeln!(out, "(declare-const ok{id} Bool)").unwrap();
        writeln!(out, "(assert (= v{id} {value}))").unwrap();
        writeln!(out, "(assert (= ok{id} {valid}))").unwrap();
    }
    out
}

fn range(symbol: &str, ty: Type) -> String {
    format!("(and (<= 0 {symbol}) (<= {symbol} {}))", ty.max())
}

fn definition(id: Id, node: Node) -> (String, String) {
    let binary =
        |op: &str, a: Id, b: Id| (format!("({op} v{a} v{b})"), format!("(and ok{a} ok{b})"));
    // Int computes the exact mathematical result. Testing its range at
    // the operation catches overflow even if a later cast would fit.
    let checked = |(value, valid): (String, String)| {
        let fits = range(&format!("v{id}"), node.ty);
        (value, format!("(and {valid} {fits})"))
    };

    match node.op {
        Op::Input(index) => (format!("i{index}"), "true".into()),
        Op::Bool(value) => (value.to_string(), "true".into()),
        Op::U64(value) => (value.to_string(), "true".into()),
        Op::Wide(a) => (format!("v{a}"), format!("ok{a}")),
        Op::Narrow(a) => checked((format!("v{a}"), format!("ok{a}"))),
        Op::Defined(a) => (format!("ok{a}"), "true".into()),
        Op::Not(a) => (format!("(not v{a})"), format!("ok{a}")),
        Op::And(a, b) => binary("and", a, b),
        Op::Or(a, b) => binary("or", a, b),
        Op::Eq(a, b) => binary("=", a, b),
        Op::Lt(a, b) => binary("<", a, b),
        Op::Le(a, b) => binary("<=", a, b),
        Op::Add(a, b) => checked(binary("+", a, b)),
        Op::Sub(a, b) => checked(binary("-", a, b)),
        Op::Mul(a, factor) => checked((format!("(* {factor} v{a})"), format!("ok{a}"))),
        // Z3 leaves division by zero underspecified. A fixed dummy value
        // keeps the query linear and the result explicitly undefined.
        Op::Div(_, 0) => ("0".into(), "false".into()),
        Op::Div(a, divisor) => (format!("(div v{a} {divisor})"), format!("ok{a}")),
        // Only the selected branch executes. A failed condition always
        // invalidates the expression, even if its two branches agree.
        Op::If(c, a, b) => (
            format!("(ite v{c} v{a} v{b})"),
            format!("(and ok{c} (ite v{c} ok{a} ok{b}))"),
        ),
    }
}

#[cfg(test)]
mod tests;
