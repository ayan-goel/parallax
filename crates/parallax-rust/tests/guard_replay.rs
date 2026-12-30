//! Check the new grammar on real fee obligations and enforce the old boundary.
use parallax_engine::policy::{Decision, Outcome};
use parallax_rust::{audit_source, compare};
use serde_json::json;

const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");
const BASE: &[u8] = include_bytes!("../../../examples/fees/before.rs");
const PREVIOUS: &[u8] = include_bytes!("../../../examples/fees/after.rs");
const EXCLUSIONS: &str = include_str!("../../../examples/fees/exclusions.rs");

#[tokio::test]
async fn exclusion_guard_preserves_the_discount_until_the_boundary_is_moved() {
    let faulty = EXCLUSIONS.replace("<=", "<");
    for (source, decision) in [(EXCLUSIONS, Decision::Pass), (&faulty, Decision::Fail)] {
        let candidate = source.as_bytes();
        let checked = compare(SPEC, BASE, candidate, 5000).await.unwrap();
        assert_eq!(checked.frontend_version, "0.1.0+chains.1");
        assert_eq!(checked.decision, decision, "{:?}", checked.diagnostic);
        assert_eq!(checked.results.len(), 5);
        for claim in &checked.results {
            let expected = if decision == Decision::Fail && claim.id == "FEE-01" {
                Outcome::Refuted
            } else {
                Outcome::Proven
            };
            assert_eq!(claim.outcome, expected);
        }
        if decision == Decision::Fail {
            let witness = checked
                .replays
                .iter()
                .find(|r| r.purpose == "violation")
                .unwrap();
            assert_eq!(witness.inputs["monthly_volume"], "100000000");
            assert_eq!(witness.inputs["enterprise"], "true");
            assert_eq!(witness.expected, witness.observed);
            assert_ne!(witness.observed[0], witness.observed[1]);
        }
        let bytes = serde_json::to_vec(&checked).unwrap();
        let replay = audit_source(&bytes, SPEC, BASE, candidate, 5000).await;
        assert_eq!(replay.exit_code, 0, "{:?}", replay.diagnostic);
        assert_eq!(replay.compiled_replays, checked.replays.len());
        assert_eq!(json!(replay.saved_decision), json!(decision));
    }
}

#[tokio::test]
async fn historical_tag_accepts_old_syntax_and_rejects_a_downgrade_on_either_side() {
    for (base, candidate, allowed) in [
        (BASE, PREVIOUS, true),
        (BASE, EXCLUSIONS.as_bytes(), false),
        (EXCLUSIONS.as_bytes(), PREVIOUS, false),
    ] {
        let mut original = compare(SPEC, base, candidate, 5000).await.unwrap();
        assert!(original.report.is_some());
        original.frontend_version = "0.1.0+branches.1";
        let bytes = serde_json::to_vec(&original).unwrap();
        let replay = audit_source(&bytes, SPEC, base, candidate, 5000).await;
        if allowed {
            assert_eq!(replay.exit_code, 0, "{:?}", replay.diagnostic);
            assert_eq!(replay.compiled_replays, 5);
        } else {
            assert_eq!(replay.exit_code, 2);
            assert!(replay.model_audit.is_none());
            assert_eq!(replay.compiled_replays, 0);
        }
    }
}
