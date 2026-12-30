//! A condition outside the grammar must fail at the same translation boundary
//! for inspection, verification and concrete replay, even when unreachable.
use parallax_engine::policy::Outcome;
use parallax_rust::{
    compare,
    inspect::{inspect, inspect_with_spans},
    replay,
};

const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");
const BASE: &[u8] = include_bytes!("../../../examples/fees/before.rs");

async fn reject(body: &str) {
    let function = format!(
        "pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {{
            {body}
        }}"
    );
    let source = function.as_bytes();
    let reason = inspect(SPEC, source).expect_err(body);
    assert_eq!(
        inspect_with_spans(SPEC, source).unwrap_err(),
        reason,
        "{body}"
    );

    let pair = compare(SPEC, BASE, source, 5000).await.unwrap();
    let diagnostic = format!("candidate:{reason}");
    assert_eq!(pair.diagnostic.as_ref(), Some(&diagnostic), "{body}");
    assert_eq!(pair.exit_code, 2, "{body}");
    assert_eq!(pair.results.len(), 5);
    assert!(pair
        .results
        .iter()
        .all(|r| r.outcome == Outcome::Unsupported));
    assert!(pair.model.is_none() && pair.report.is_none() && pair.compiler.is_none());
    assert!(pair.replays.is_empty());

    // Translation must reject the candidate before attempting to read inputs.
    let point = replay(SPEC, BASE, source, &Default::default()).await;
    assert_eq!(point.err().as_ref(), Some(&diagnostic), "{body}");
}

async fn reject_condition(condition: &str) {
    reject(&format!("if {condition} {{ amount }} else {{ 0 }}")).await;
    reject(&format!(
        "let rate = if {condition} {{ 250 }} else {{ 290 }};
         ((u128::from(amount) * rate) / 10_000) as u64"
    ))
    .await;
}

#[tokio::test]
async fn require_boolean_negation_and_unsigned_literal_comparisons() {
    for condition in [
        // In Rust ! on an integer complements its bits before comparison.
        "!amount == 0",
        "!monthly_volume != 1",
        "!!enterprise",
        "!(amount <= 1)",
        "enterprise == true",
        "enterprise != 0",
        "!enterprise == 0",
        "enterprise || enterprise < 1",
        "amount || monthly_volume < 100",
        "!missing && amount == 1",
        "enterprise || unknown != 2",
        "0 == amount",
        "amount <= monthly_volume",
        "amount == 0u64",
        "amount != 0x1",
        "amount < -1",
        "monthly_volume <= 18_446_744_073_709_551_616",
    ] {
        reject_condition(condition).await;
    }
}

#[tokio::test]
async fn consume_complete_operators_and_reject_mixed_or_excessive_chains() {
    // syn recognizes compound assignments and shifts as single binary
    // operators. Neither a comparison prefix nor a literal RHS admits them.
    for op in [
        "+", "-", "*", "/", "%", "^", "&", "|", "<<", ">>", "&&", "||", "+=", "-=", "*=", "/=",
        "%=", "^=", "&=", "|=", "<<=", ">>=",
    ] {
        reject_condition(&format!("amount{op}1")).await;
    }
    for condition in [
        "amount = 1",
        "amount === 0",
        "amount ! = 0",
        "amount < = 1",
        "amount > = 1",
        "amount <// comparison break\n= 1",
        "amount !// comparison break\n= 0",
        "amount != 0 == true",
        "amount != 1 && enterprise",
        "enterprise | amount == 0",
        "enterprise | | amount == 0",
        "enterprise & amount != 0",
        "enterprise || !enterprise",
        "enterprise || amount != 0 && monthly_volume >= 5",
        "amount > 0 && amount < 4 || monthly_volume > 1",
        "amount > 0 && amount < 4 && amount != 1 && amount != 2 && amount != 3",
        "enterprise || amount == 0 || amount == 1 || amount == 2 || amount == 3",
        "amount > 0 && monthly_volume < 4 && enterprise",
        "amount > 0 && monthly_volume < 4 && amount / monthly_volume == 1",
        "enterprise && amount == 0 && monthly_volume as u8 == 0",
        "enterprise || amount < 2 || panic!()",
        "!enterprise && amount < 1 || enterprise",
        "enterprise || amount <= 1u128",
        "enterprise || amount == 1 + 1",
        "enterprise || amount == 0; true",
        "enterprise || amount == 0 {} else {} if enterprise",
    ] {
        reject_condition(condition).await;
    }
}

#[tokio::test]
async fn reject_partial_operations_even_in_short_circuited_or_impossible_paths() {
    for condition in [
        "enterprise || amount / monthly_volume == 0",
        "!enterprise && amount - 1 != 0",
        "enterprise || amount + 1 <= 2",
        "enterprise || dangerous() == 0",
        "enterprise || panic!()",
        "!enterprise && amount as u8 != 1",
    ] {
        reject_condition(condition).await;
    }

    for body in [
        "if amount < 0 { ((u128::from(amount) * 2) / 1) as u64 } else { amount }",
        "if enterprise || amount <= 18446744073709551615 {
            amount
        } else { ((u128::from(amount) * 1) / 0) as u64 }",
        "let rate = if amount < 0 { 11 } else { 1 };
         ((u128::from(amount) * rate) / 10) as u64",
        "let rate = if !enterprise || monthly_volume != 1 { 1 } else { 0 };
         ((u128::from(amount) * rate) / 0) as u64",
        "let amount = if amount == 0 { 1 } else { 2 };
         ((u128::from(amount) * amount) / 2) as u64",
    ] {
        reject(body).await;
    }
}
