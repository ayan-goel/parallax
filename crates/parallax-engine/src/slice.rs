//! Deterministic, self-contained SMT for one goal of an already validated program.

use crate::{
    ir::{Goal, Id, Node, Op, Program},
    smt,
};

/// Keep the declared input order for witness replay. Only the returned goal's
/// IDs refer to the new prefix. Concrete replay still uses the original program.
pub(crate) fn isolated(program: &Program, goal: Goal) -> (String, Goal) {
    let mut mapped = vec![None; program.nodes.len()];
    let mut nodes = Vec::new();

    // INVARIANT: irrelevant inputs keep their original bounds and positions.
    // Dropping them would change the domain and solver assignment layout.
    for (id, node) in program.nodes.iter().enumerate() {
        if let Op::Input(index) = node.op {
            debug_assert_eq!(index, nodes.len());
            mapped[id] = Some(index);
            nodes.push(*node);
        }
    }

    // Traverse operands in expression order, independent of binding order.
    // An explicit postorder stack handles deep chains without expanding shared nodes.
    let mut stack = vec![(goal.assertion, false), (goal.when, false)];
    while let Some((id, exiting)) = stack.pop() {
        if mapped[id].is_some() {
            continue;
        }
        let Node { ty, op } = program.nodes[id];
        if exiting {
            let op = map_operands(op, |child| mapped[child].expect("operand precedes parent"));
            mapped[id] = Some(nodes.len());
            nodes.push(Node { ty, op });
        } else {
            stack.push((id, true));
            let start = stack.len();
            map_operands(op, |child| {
                stack.push((child, false));
                child
            });
            stack[start..].reverse();
        }
    }

    let goal = Goal {
        when: mapped[goal.when].expect("visited guard"),
        assertion: mapped[goal.assertion].expect("visited assertion"),
    };
    // Only the emitter consumes this reduced program. Unrelated outputs are
    // absent and must never be read through its remapped IDs.
    let slice = Program {
        nodes,
        outputs: Vec::new(),
        goals: vec![goal],
    };
    (smt::encode(&slice), goal)
}

// Traversal and remapping share this exhaustive list so neither can silently
// omit definedness, a strict Boolean operand or an unselected branch.
pub(crate) fn map_operands(op: Op, mut map: impl FnMut(Id) -> Id) -> Op {
    use Op::*;
    match op {
        Input(_) | Bool(_) | U64(_) => op,
        Wide(a) => Wide(map(a)),
        Narrow(a) => Narrow(map(a)),
        Defined(a) => Defined(map(a)),
        Not(a) => Not(map(a)),
        And(a, b) => And(map(a), map(b)),
        Or(a, b) => Or(map(a), map(b)),
        Eq(a, b) => Eq(map(a), map(b)),
        Lt(a, b) => Lt(map(a), map(b)),
        Le(a, b) => Le(map(a), map(b)),
        Add(a, b) => Add(map(a), map(b)),
        Sub(a, b) => Sub(map(a), map(b)),
        Mul(a, k) => Mul(map(a), k),
        Div(a, k) => Div(map(a), k),
        If(c, a, b) => If(map(c), map(a), map(b)),
    }
}

#[cfg(test)]
mod tests;
