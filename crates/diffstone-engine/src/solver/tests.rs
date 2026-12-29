use super::*;

#[test]
fn accepts_only_complete_responses() {
    assert_eq!(parse("unsat\n", "", 1), Answer::Unsat);
    assert!(matches!(parse("unknown", "", 1), Answer::Unknown(_)));
    assert_eq!(
        parse("sat", "((i0 123)\n (i1 false) (i2 true))\n", 3),
        Answer::Sat(vec!["123".into(), "false".into(), "true".into()])
    );
    for (status, body) in [
        ("", ""),
        ("unsat", "sat"),
        ("unknown", "(error \"bad command\")"),
        ("unsupported", "unsat"),
        ("sat", ""),
        ("sat", "((i0 1))"),
        ("sat", "((i0 1) (i0 false))"),
        ("sat", "((i1 1) (i0 false))"),
        ("sat", "((i0 1) (i1 2) (i2 3))"),
        ("sat", "((i0 (- 1)) (i1 2))"),
        ("sat", "((i0 bad) (i1 2))"),
        ("sat", "((i0 1 extra) (i1 2))"),
        ("sat", "((i0 1) (i1 2))\nunsat"),
        ("sat", "((i0 1) (i1 2)"),
    ] {
        assert!(
            matches!(parse(status, body, 2), Answer::Error(_)),
            "{status} {body}"
        );
    }
}

const BUDGET: Duration = Duration::from_secs(5);

#[tokio::test]
async fn z3_round_trips_boolean_and_wide_integer_inputs() {
    assert!(version(BUDGET).await.unwrap().starts_with("Z3 version "));
    let query = format!(
        "(set-logic QF_LIA)
        (declare-const i0 Int)
        (declare-const i1 Bool)
        (declare-const i2 Int)
        (assert (= i0 {}))
        (assert (not i1))
        (assert (= i2 0))
        (check-sat)",
        u128::MAX
    );
    assert_eq!(
        solve(&query, 3, BUDGET).await,
        Answer::Sat(vec![u128::MAX.to_string(), "false".into(), "0".into()])
    );
}

#[tokio::test]
async fn z3_unsat_does_not_request_an_unavailable_model() {
    let query = "(declare-const i0 Int) (assert (> i0 10)) (assert (< i0 5)) (check-sat)";
    assert_eq!(solve(query, 1, BUDGET).await, Answer::Unsat);
}

#[tokio::test]
async fn solver_and_launch_failures_are_errors() {
    let query = "(assert missing_symbol) (assert false) (check-sat)";
    assert!(matches!(solve(query, 1, BUDGET).await, Answer::Error(_)));
    let missing = Command::new("missing-diffstone-test-executable");
    assert!(matches!(
        run(missing, query, 1, BUDGET).await,
        Answer::Error(_)
    ));
}

#[tokio::test]
async fn exhausted_time_budget_is_incomplete() {
    assert!(matches!(
        solve("(assert false) (check-sat)", 1, Duration::ZERO).await,
        Answer::Unknown(_)
    ));
}

#[cfg(unix)]
#[tokio::test]
async fn a_hanging_process_cannot_block_the_run() {
    let mut command = Command::new("sleep");
    command.arg("30");
    let answer = timeout(
        BUDGET,
        run(command, "(check-sat)", 1, Duration::from_millis(100)),
    )
    .await
    .expect("deadline must include the read from stdout");
    assert!(matches!(answer, Answer::Unknown(_)));
}

#[tokio::test]
async fn rejects_oversized_or_truncated_responses() {
    assert!(read_limited(&b"123456"[..], 5).await.is_err());
    assert_eq!(read_limited(&b"12345"[..], 5).await.unwrap(), "12345");
}
