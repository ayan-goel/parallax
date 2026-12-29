use super::*;
use std::time::Duration;

use crate::{
    compile::compile,
    ir::{Model, Specification, Type},
    solver::{self, Answer},
};
use serde_json::Value;

const SPEC: &[u8] = include_bytes!("../../../../examples/fees/spec.json");
const GOOD: &[u8] = include_bytes!("../../../../examples/fees/correct.json");
const THRESHOLD: &[u8] = include_bytes!("../../../../examples/fees/threshold.json");

fn fees(model: &[u8]) -> Program {
    let spec: Specification = serde_json::from_slice(SPEC).unwrap();
    let model: Model = serde_json::from_slice(model).unwrap();
    compile(&spec, &model).unwrap()
}

async fn query(smt: &str, inputs: usize, assertion: &str) -> Answer {
    let text = format!("{smt}(assert {assertion})\n(check-sat)");
    solver::solve(&text, inputs, Duration::from_secs(5)).await
}

async fn equivalent(program: &Program, goal: Goal, inputs: usize) {
    let (prefix, selected) = isolated(program, goal);
    // Share the input constants, then give the sliced values a separate namespace.
    // Asking for any differing value or validity bit compares all input assignments,
    // even when both encodings would return sat on different witnesses.
    let mut joined = smt::encode(program);
    for line in prefix.lines() {
        if line.starts_with("(set-logic") || line.starts_with("(declare-const i") {
            continue;
        }
        joined.push_str(&line.replace(" v", " slice_v").replace(" ok", " slice_ok"));
        joined.push('\n');
    }
    let differs = |a, b| format!("(or (distinct v{a} slice_v{b}) (distinct ok{a} slice_ok{b}))");
    let difference = format!(
        "(or {} {})",
        differs(goal.when, selected.when),
        differs(goal.assertion, selected.assertion)
    );
    assert_eq!(query(&joined, inputs, &difference).await, Answer::Unsat);
}

#[tokio::test]
async fn both_fee_models_preserve_all_guard_and_assertion_semantics() {
    for bytes in [GOOD, THRESHOLD] {
        let program = fees(bytes);
        for &goal in &program.goals {
            equivalent(&program, goal, 3).await;
        }
        let (prefix, goal) = isolated(&program, program.goals[0]);
        let violation = format!("(and v{} (not v{}))", goal.when, goal.assertion);
        let result = query(&prefix, 3, &violation).await;
        if bytes == GOOD {
            assert_eq!(result, Answer::Unsat);
        } else {
            let Answer::Sat(inputs) = result else {
                panic!("expected threshold counterexample")
            };
            assert_eq!(&inputs[1..], &["100000000", "true"]);
        }
    }
}

#[test]
fn only_reachable_changes_affect_the_isolated_encoding() {
    let baseline = fees(GOOD);
    let threshold = fees(THRESHOLD);
    let mut modified: Value = serde_json::from_slice(GOOD).unwrap();
    let bindings = modified["bindings"].as_array_mut().unwrap();
    bindings.swap(0, 1);
    bindings.swap(2, 3);
    bindings.insert(
        0,
        serde_json::json!({"name":"unused","value":{"div":[{"u64":1212121212},0]}}),
    );
    let reordered = fees(&serde_json::to_vec(&modified).unwrap());
    assert_ne!(smt::encode(&baseline), smt::encode(&reordered));
    for i in 0..5 {
        let check = |p: &Program| {
            let (prefix, goal) = isolated(p, p.goals[i]);
            assert!(!prefix.contains("1212121212"));
            (prefix, goal.when, goal.assertion)
        };
        assert_eq!(check(&baseline), check(&reordered));
        assert_eq!(check(&baseline) == check(&threshold), i == 2);
    }
}

#[tokio::test]
async fn preserve_unread_input_bounds_undefinedness_and_strict_booleans() {
    use Op::*;
    let nodes = [
        (Type::Bool, Input(0)),
        (Type::U64, Input(1)),
        (Type::U128, Input(2)),
        (Type::U64, U64(777)),
        (Type::U64, U64(1)),
        (Type::U64, Sub(1, 4)),
        (Type::U64, Add(1, 4)),
        (Type::U64, Div(5, 0)),
        (Type::U64, If(0, 6, 7)),
        (Type::Bool, Defined(8)),
        (Type::Bool, Lt(7, 4)),
        (Type::Bool, Or(0, 10)),
        (Type::Bool, And(11, 9)),
    ]
    .into_iter()
    .map(|(ty, op)| Node { ty, op })
    .collect();
    let goal = Goal {
        when: 9,
        assertion: 12,
    };
    let program = Program {
        nodes,
        outputs: vec![8],
        goals: vec![goal],
    };
    equivalent(&program, goal, 3).await;
    let (prefix, selected) = isolated(&program, goal);
    assert!(!prefix.contains("777"));
    let beyond = format!("(or (< i2 0) (> i2 {}))", u128::MAX);
    assert_eq!(query(&prefix, 3, &beyond).await, Answer::Unsat);
    let invalid = format!(
        "(or ok{} (distinct v{} (and i0 (< i1 {}))))",
        selected.assertion,
        selected.when,
        u64::MAX
    );
    assert_eq!(query(&prefix, 3, &invalid).await, Answer::Unsat);
    let endpoints = format!("(and i0 (= i1 0) (= i2 {}))", u128::MAX);
    assert_eq!(
        query(&prefix, 3, &endpoints).await,
        Answer::Sat(vec!["true".into(), "0".into(), u128::MAX.to_string()])
    );
}

#[test]
fn deep_shared_operands_are_emitted_once() {
    let mut nodes = vec![Node {
        ty: Type::Bool,
        op: Op::Input(0),
    }];
    for i in 0..4095 {
        nodes.push(Node {
            ty: Type::Bool,
            op: Op::And(i, i),
        });
    }
    let goal = Goal {
        when: 4094,
        assertion: 4095,
    };
    let program = Program {
        nodes,
        outputs: vec![],
        goals: vec![goal],
    };
    let (prefix, _) = isolated(&program, goal);
    assert_eq!(prefix.matches("(declare-const v").count(), 4096);
}
