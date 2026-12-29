use parallax_engine::policy::{Decision, Outcome};
use parallax_rust::compare;

const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");
const BASE: &[u8] = include_bytes!("../../../examples/fees/before.rs");
const AFTER: &[u8] = include_bytes!("../../../examples/fees/after.rs");
const BRANCHES: &[u8] = include_bytes!("../../../examples/fees/branches.rs");
const BAD: &[u8] = include_bytes!("../../../examples/fees/threshold.rs");
const EQUIV: &[u8] = include_bytes!("../../../examples/fees/equivalent.rs");
const UNSUPPORTED: &[u8] = include_bytes!("../../../examples/fees/unsupported.rs");

#[tokio::test]
async fn good_fee_pair_and_equivalent_refactor_are_proven() {
    let mut hashes = vec![];
    for (source, last_line) in [(AFTER, 8), (EQUIV, 8), (BRANCHES, 12)] {
        let result = compare(SPEC, BASE, source, 5000).await.unwrap();
        assert_eq!(result.decision, Decision::Pass, "{:?}", result.diagnostic);
        assert_eq!(result.results.len(), 5);
        assert!(result.results.iter().all(|f| f.outcome == Outcome::Proven));
        assert_eq!(result.replays.len(), 5);
        assert_eq!(result.base.start_line, Some(1));
        assert_eq!(result.candidate.end_line, Some(last_line));
        assert_ne!(result.base.sha256, result.candidate.sha256);
        assert!(result.compiler.unwrap().version.starts_with("rustc "));
        let report = result.report.unwrap();
        assert_eq!(report.target, "model_only");
        assert_eq!(result.target, "restricted_rust");
        assert!(!hashes.contains(&result.candidate.sha256));
        hashes.push(result.candidate.sha256);
    }
}

async fn confirm_threshold(source: &[u8]) {
    let result = compare(SPEC, BASE, source, 5000).await.unwrap();
    assert_eq!(result.decision, Decision::Fail, "{:?}", result.diagnostic);
    assert_eq!(result.results[0].outcome, Outcome::Refuted);
    assert!(result.results[1..]
        .iter()
        .all(|f| f.outcome == Outcome::Proven));
    let witness = result
        .replays
        .iter()
        .find(|r| r.purpose == "violation")
        .unwrap();
    assert_eq!(witness.id, "FEE-01");
    assert_eq!(witness.inputs["monthly_volume"], "100000000");
    assert_eq!(witness.inputs["enterprise"], "true");
    assert_eq!(witness.expected, witness.observed);
    assert_ne!(witness.observed[0], witness.observed[1]);
}

#[tokio::test]
async fn threshold_is_confirmed_by_both_compiled_functions() {
    confirm_threshold(BAD).await;
    let faulty = std::str::from_utf8(BRANCHES)
        .unwrap()
        .replace("monthly_volume > ", "monthly_volume >= ");
    assert_ne!(faulty.as_bytes(), BRANCHES);
    confirm_threshold(faulty.as_bytes()).await;
}

#[tokio::test]
async fn off_by_one_inside_discount_branch_loses_exactly_the_first_cent() {
    let faulty = std::str::from_utf8(BRANCHES)
        .unwrap()
        .replace("amount >= 40", "amount > 40");
    let result = compare(SPEC, BASE, faulty.as_bytes(), 5000).await.unwrap();
    assert_eq!(result.decision, Decision::Fail, "{:?}", result.diagnostic);
    assert_eq!(result.results.len(), 5);
    for claim in &result.results {
        let expected = if claim.id == "FEE-02" {
            Outcome::Refuted
        } else {
            Outcome::Proven
        };
        assert_eq!(claim.outcome, expected);
    }
    let replay = result
        .replays
        .iter()
        .find(|r| r.purpose == "violation")
        .unwrap();
    assert_eq!(replay.id, "FEE-02");
    assert_eq!(replay.inputs["amount"], "40");
    assert_eq!(replay.inputs["enterprise"], "true");
    assert!(replay.inputs["monthly_volume"].parse::<u64>().unwrap() > 100_000_000);
    assert_eq!(replay.expected, replay.observed);
    assert_eq!(replay.observed, [1, 0]);
}

#[tokio::test]
async fn unsupported_source_and_empty_budgets_are_incomplete() {
    let result = compare(SPEC, BASE, UNSUPPORTED, 5000).await.unwrap();
    assert_eq!(result.exit_code, 2);
    assert!(result.diagnostic.unwrap().starts_with("candidate:3:"));
    assert!(result
        .results
        .iter()
        .all(|f| f.outcome == Outcome::Unsupported));
    assert_eq!(result.results.len(), 5);
    assert!(result.compiler.is_none() && result.report.is_none());
    let result = compare(SPEC, BASE, BAD, 0).await.unwrap();
    assert!(result.compiler.is_none());
    assert!(result.results.iter().all(|f| f.outcome == Outcome::Unknown));
    assert_eq!(result.exit_code, 2);
}

#[tokio::test]
async fn scheduling_capacity_uses_the_same_frontend() {
    let spec = include_bytes!("../../../examples/capacity/spec.json");
    let base = include_bytes!("../../../examples/capacity/before.rs");
    let good = include_bytes!("../../../examples/capacity/after.rs");
    let bad = include_bytes!("../../../examples/capacity/regression.rs");
    let result = compare(spec, base, good, 5000).await.unwrap();
    assert_eq!(result.exit_code, 0, "{:?}", result.diagnostic);
    assert_eq!(result.results.len(), 3);
    let result = compare(spec, base, bad, 5000).await.unwrap();
    assert_eq!(result.exit_code, 1);
    let witness = result
        .replays
        .iter()
        .find(|r| r.purpose == "violation")
        .unwrap();
    assert_eq!(witness.id, "CAP-01");
    assert_eq!(witness.observed, [8, 9]);
    assert_eq!(witness.inputs["priority"], "false");
}

#[tokio::test]
async fn broken_baseline_refutes_its_own_reference() {
    let edited = std::str::from_utf8(BASE).unwrap().replace("290", "291");
    let result = compare(SPEC, edited.as_bytes(), AFTER, 5000).await.unwrap();
    assert_eq!(result.exit_code, 1);
    assert_eq!(result.results[2].id, "FEE-03");
    assert_eq!(result.results[2].outcome, Outcome::Refuted);
    assert!(result
        .replays
        .iter()
        .any(|r| r.id == "FEE-03" && r.purpose == "violation" && r.expected == r.observed));
}

#[tokio::test]
async fn incompatible_interfaces_and_ambiguous_columns_fail_closed() {
    let different_name = std::str::from_utf8(AFTER)
        .unwrap()
        .replace("fee_cents", "other");
    let result = compare(SPEC, BASE, different_name.as_bytes(), 5000)
        .await
        .unwrap();
    assert_eq!(result.exit_code, 2);
    assert!(result.diagnostic.unwrap().contains("function name differs"));
    let mut spec: serde_json::Value = serde_json::from_slice(SPEC).unwrap();
    spec["outputs"][0]["type"] = "u128".into();
    let result = compare(&serde_json::to_vec(&spec).unwrap(), BASE, AFTER, 5000)
        .await
        .unwrap();
    assert_eq!(result.exit_code, 2);
    assert!(result.compiler.is_none());
    assert!(compare(b"{}", BASE, AFTER, 5000).await.is_err());
}
