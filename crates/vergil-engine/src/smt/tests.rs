use super::encode;
use crate::ir::{Node, Op::*, Program, Type};
use crate::solver::{self, Answer};
use std::time::Duration;

fn prefix(instructions: &[(Type, crate::ir::Op)]) -> String {
    let nodes = instructions
        .iter()
        .map(|&(ty, op)| Node { ty, op })
        .collect();
    encode(&Program {
        nodes,
        outputs: vec![],
        goals: vec![],
    })
}

async fn check(prefix: &str, assertion: &str, expected: Answer) {
    let query = format!("{prefix}(assert {assertion})\n(check-sat)");
    let actual = solver::solve(&query, 1, Duration::from_secs(5)).await;
    assert_eq!(actual, expected, "{query}");
}

#[tokio::test]
async fn input_domains_include_both_endpoints_and_exclude_neighbors() {
    for ty in [Type::U64, Type::U128] {
        let prefix = prefix(&[(ty, Input(0))]);
        let max = ty.max();
        for value in [0, max] {
            check(
                &prefix,
                &format!("(and ok0 (= v0 {value}))"),
                Answer::Sat(vec![value.to_string()]),
            )
            .await;
        }
        check(
            &prefix,
            &format!("(or (< i0 0) (> i0 {max}) (not ok0) (distinct v0 i0))"),
            Answer::Unsat,
        )
        .await;
    }
}

#[tokio::test]
async fn narrowing_and_arithmetic_use_checked_width_at_each_step() {
    let prefix = prefix(&[
        (Type::U64, Input(0)),
        (Type::U64, U64(1)),
        (Type::U64, Add(0, 1)),
        (Type::U64, Sub(0, 1)),
        (Type::U64, Mul(0, 290)),
        (Type::U128, Wide(0)),
        (Type::U128, Mul(5, 290)),
        (Type::U128, Div(6, 10000)),
        (Type::U64, Narrow(7)),
        (Type::U64, Narrow(6)),
        (Type::U128, Wide(4)),
    ]);
    let max = u128::from(u64::MAX);
    // A vacuous proof would hide a translator that constrained intermediate
    // variables to their type range even on overflowing inputs.
    for value in [0, 39, max] {
        let fee = value * 290 / 10000;
        check(
            &prefix,
            &format!("(and (= i0 {value}) ok8 (= v8 {fee}))"),
            Answer::Sat(vec![value.to_string()]),
        )
        .await;
    }
    let expected = format!(
        "(and (= ok2 (< i0 {max})) (= ok3 (> i0 0))
              (= ok4 (<= i0 {})) ok5 ok6 ok7 ok8 (= ok9 ok4) (= ok10 ok4)
              (= v8 (div (* 290 i0) 10000))
              (=> ok2 (= v2 (+ i0 1))) (=> ok3 (= v3 (- i0 1))))",
        max / 290
    );
    check(&prefix, &format!("(not {expected})"), Answer::Unsat).await;
}

#[tokio::test]
async fn u128_overflow_is_observable() {
    let prefix = prefix(&[
        (Type::U128, Input(0)),
        (Type::U128, Mul(0, 2)),
        (Type::Bool, Defined(1)),
    ]);
    check(
        &prefix,
        &format!("(and (= i0 {}) ok2 (not v2))", u128::MAX),
        Answer::Sat(vec![u128::MAX.to_string()]),
    )
    .await;
    check(
        &prefix,
        &format!("(not (and ok2 (= v2 (<= i0 {}))))", u128::MAX / 2),
        Answer::Unsat,
    )
    .await;
}

#[tokio::test]
async fn if_is_lazy_but_boolean_operators_are_strict() {
    let prefix = prefix(&[
        (Type::Bool, Input(0)),
        (Type::U64, U64(1)),
        (Type::U64, Div(1, 0)),
        (Type::U64, If(0, 1, 2)),
        (Type::Bool, Defined(3)),
        (Type::Bool, Lt(2, 1)),
        (Type::Bool, Bool(false)),
        (Type::Bool, And(6, 5)),
        (Type::Bool, Not(6)),
        (Type::Bool, Or(8, 5)),
        (Type::Bool, Eq(0, 4)),
        (Type::Bool, If(5, 6, 6)),
        (Type::Bool, Le(1, 1)),
        (Type::Bool, Lt(1, 1)),
    ]);
    check(&prefix, "ok3", Answer::Sat(vec!["true".into()])).await;
    check(&prefix, "(not ok3)", Answer::Sat(vec!["false".into()])).await;
    check(
        &prefix,
        "(not (and (not ok2) (= ok3 i0) (=> ok3 (= v3 1)) ok4 (= v4 i0)
             (not ok5) (not ok7) ok8 v8 (not ok9) ok10 v10 (not ok11) ok12 v12 ok13 (not v13)))",
        Answer::Unsat,
    )
    .await;
}
