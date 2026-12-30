//! The same predicate can appear in an eager factor or a return branch.
use parallax_engine::{eval::evaluate, ir::Specification, policy::Outcome};
use parallax_rust::{audit_source, compare, inspect::inspect_with_spans};
use serde_json::json;
use std::collections::BTreeMap;

const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");
const BASE: &[u8] = include_bytes!("../../../examples/fees/before.rs");
const CHAIN: &str = include_str!("../../../examples/fees/chained.rs");
const OLD: &[u8] = include_bytes!("../../../examples/fees/exclusions.rs");

#[path = "../../../examples/fees/chained.rs"]
mod fee;

macro_rules! probe {
    ($name:ident, $function:item) => {
        mod $name {
            pub const SOURCE: &[u8] = stringify!($function).as_bytes();
            $function
        }
    };
}

probe!(
    range,
    pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
        let rate = if !enterprise || amount == 0 || monthly_volume <= 100_000_000 || amount > 10_000
        {
            290
        } else {
            250
        };
        ((u128::from(amount) * rate) / 10_000) as u64
    }
);
probe!(
    numeric,
    pub fn fee_cents(amount: u64, monthly_volume: u64, _enterprise: bool) -> u64 {
        if amount >= 35 && monthly_volume != 0 && amount < 40 {
            1
        } else if amount == 0 || monthly_volume == 1 {
            2
        } else {
            3
        }
    }
);

#[tokio::test]
async fn compiled_chains_agree_at_endpoints_and_seeded_assignments() {
    let spec: Specification = serde_json::from_slice(SPEC).unwrap();
    let model = compare(SPEC, range::SOURCE, numeric::SOURCE, 0)
        .await
        .unwrap()
        .model
        .unwrap();
    let fees = compare(SPEC, BASE, CHAIN.as_bytes(), 0)
        .await
        .unwrap()
        .model
        .unwrap();
    let check = |amount: u64, volume: u64, enterprise: bool| {
        let args = BTreeMap::from([
            ("amount".into(), amount.to_string()),
            ("monthly_volume".into(), volume.to_string()),
            ("enterprise".into(), enterprise.to_string()),
        ]);
        let pair = evaluate(&spec, &model, &args).unwrap();
        assert_eq!(
            pair.outputs["old_fee"],
            Some(range::fee_cents(amount, volume, enterprise).to_string())
        );
        assert_eq!(
            pair.outputs["new_fee"],
            Some(numeric::fee_cents(amount, volume, enterprise).to_string())
        );
        let actual = evaluate(&spec, &fees, &args).unwrap();
        assert_eq!(
            actual.outputs["new_fee"],
            Some(fee::fee_cents(amount, volume, enterprise).to_string())
        );
    };
    for amount in [0, 1, 34, 35, 39, 40, 41, 9999, 10000, 10001, u64::MAX] {
        for volume in [0, 1, 99_999_999, 100_000_000, 100_000_001, u64::MAX] {
            for flag in [false, true] {
                check(amount, volume, flag);
            }
        }
    }
    let mut seed = 20261230u64;
    let mut next = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        seed
    };
    for _ in 0..2048 {
        check(next(), next(), next() >> 63 == 1);
    }
}

#[tokio::test]
async fn replay_uses_the_exact_grammar_and_finds_the_first_discounted_cent() {
    let changed = CHAIN.replace("amount < 40", "amount <= 40");
    for (source, code) in [(CHAIN, 0), (&changed, 1)] {
        let mut report = compare(SPEC, BASE, source.as_bytes(), 5000).await.unwrap();
        assert_eq!(report.exit_code, code, "{:?}", report.diagnostic);
        assert_eq!(report.frontend_version, "0.1.0+chains.1");
        if code == 1 {
            assert_eq!(report.results[1].outcome, Outcome::Refuted);
            let witness = report
                .replays
                .iter()
                .find(|r| r.purpose == "violation")
                .unwrap();
            assert_eq!(witness.inputs["amount"], "40");
            assert_eq!(witness.observed, [1, 0]);
        }
        for (tag, expected) in [
            ("0.1.0+chains.1", 0),
            ("0.1.0+guards.1", 2),
            ("0.1.0+branches.1", 2),
        ] {
            report.frontend_version = tag;
            let bytes = serde_json::to_vec(&report).unwrap();
            let audit = audit_source(&bytes, SPEC, BASE, source.as_bytes(), 5000).await;
            assert_eq!(audit.exit_code, expected, "{tag}: {:?}", audit.diagnostic);
            assert_eq!(audit.model_audit.is_some(), expected == 0);
        }
    }
    let mut prior = compare(SPEC, BASE, OLD, 5000).await.unwrap();
    prior.frontend_version = "0.1.0+guards.1";
    let bytes = serde_json::to_vec(&prior).unwrap();
    assert_eq!(
        audit_source(&bytes, SPEC, BASE, OLD, 5000).await.exit_code,
        0
    );
}

#[test]
fn the_third_operand_depends_on_the_complete_lazy_prefix() {
    let report = inspect_with_spans(SPEC, CHAIN.as_bytes()).unwrap();
    let thresholds = &report.inspection.thresholds;
    assert_eq!(
        thresholds.iter().map(|t| t.operator).collect::<Vec<_>>(),
        [">", "<", "<="]
    );
    let amount = report
        .expressions
        .iter()
        .find(|e| e.threshold_index == Some(1))
        .unwrap();
    assert_eq!(amount.guards.len(), 1);
    let guard = &amount.guards[0];
    assert!(guard.required);
    let span = &report.expressions[guard.condition].span;
    assert_eq!(
        &CHAIN[span.start.byte..span.end.byte],
        "enterprise && monthly_volume > 100_000_000"
    );
    let condition = &report.inspection.return_expression;
    let prefix = json!({"if":[{"ref":"enterprise"},{"lt":[{"u64":100000000},{"ref":"monthly_volume"}]},{"bool":false}]});
    assert_eq!(
        json!(condition)["if"][0],
        json!({"if":[prefix,{"lt":[{"ref":"amount"},{"u64":40}]},{"bool":false}]})
    );
}

#[test]
fn explain_unsupported_precedence_and_length_before_compilation() {
    for (condition, message) in [
        ("enterprise && monthly_volume > 0 || amount < 40", "mixed"),
        (
            "amount > 0 && amount != 1 && amount < 40 && amount != 2 && amount != 3",
            "four",
        ),
    ] {
        let source = CHAIN.replace(
            "enterprise && monthly_volume > 100_000_000 && amount < 40",
            condition,
        );
        let error = inspect_with_spans(SPEC, source.as_bytes()).unwrap_err();
        assert!(error.contains(message), "{error}");
    }
}
