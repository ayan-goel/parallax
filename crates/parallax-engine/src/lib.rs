//! Deterministic checks for typed models. No model provider is required.

pub mod policy;
mod solver;

use std::time::Duration;

/// Exercise both solver responses so an installation check also tests witness decoding.
pub async fn check_solver() -> Result<String, String> {
    use solver::Answer;

    let timeout = Duration::from_secs(5);
    let version = solver::version(timeout).await?;
    let prefix = "(set-logic QF_LIA)\n(declare-const i0 Int)\n(assert (= i0 100))";
    let witness = format!("{prefix}\n(check-sat)");
    let impossible = format!("{prefix}\n(assert (< i0 100))\n(check-sat)");
    for (query, expected) in [
        (witness, Answer::Sat(vec!["100".into()])),
        (impossible, Answer::Unsat),
    ] {
        let actual = solver::solve(&query, 1, timeout).await;
        if actual != expected {
            return Err(format!(
                "Z3 self-check expected {expected:?}, got {actual:?}"
            ));
        }
    }
    Ok(version)
}

mod compile;
pub mod eval;
pub mod ir;
mod smt;

pub mod approval;
pub mod impact;
pub mod review;
mod slice;
mod store;
pub mod verify;

pub mod composition;

pub mod strategy;
pub mod system;
pub mod trace;
