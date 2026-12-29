use super::{decide, Claim, Decision, Outcome, Outcome::*};

fn required(attempts: &[Outcome]) -> Claim<'_> {
    Claim {
        required: true,
        approved: true,
        attempts,
    }
}

fn advisory(attempts: &[Outcome]) -> Claim<'_> {
    Claim {
        required: false,
        ..required(attempts)
    }
}

fn assert_pair(a: Claim<'_>, b: Claim<'_>, expected: Decision) {
    // Solver completion order must have no effect on the release verdict.
    assert_eq!(decide(&[a, b]), expected);
    assert_eq!(decide(&[b, a]), expected);
}

#[test]
fn proof_for_one_claim_cannot_hide_another_claims_violation() {
    assert_pair(required(&[Proven]), required(&[Refuted]), Decision::Fail);
    assert_pair(required(&[Unknown]), required(&[Refuted]), Decision::Fail);
}

#[test]
fn incomplete_attempts_can_only_be_resolved_within_the_same_claim() {
    for pending in [Unknown, Bounded, Unsupported, NotRun] {
        assert_pair(
            required(&[Proven]),
            required(&[pending]),
            Decision::Incomplete,
        );
        assert_eq!(decide(&[required(&[pending, Proven])]), Decision::Pass);
        assert_eq!(decide(&[required(&[Proven, pending])]), Decision::Pass);
    }
    assert_pair(
        required(&[Proven, Proven]),
        required(&[]),
        Decision::Incomplete,
    );
}

#[test]
fn drafts_are_incomplete_even_with_definitive_results() {
    for result in [Proven, Refuted] {
        let attempts = [result];
        let draft = Claim {
            approved: false,
            ..required(&attempts)
        };
        assert_eq!(decide(&[draft]), Decision::Incomplete);
        assert_pair(required(&[Proven]), draft, Decision::Incomplete);
        assert_pair(required(&[Refuted]), draft, Decision::Fail);
    }
}

#[test]
fn errors_and_contradictions_take_priority_over_confirmed_violations() {
    for attempts in [
        &[InfrastructureError][..],
        &[Proven, InfrastructureError],
        &[InfrastructureError, Refuted],
        &[Proven, Refuted],
        &[Refuted, Proven],
    ] {
        assert_pair(required(&[Refuted]), required(attempts), Decision::Error);
        assert_pair(required(&[Proven]), advisory(attempts), Decision::Error);
    }
}

#[test]
fn advisory_checks_never_count_toward_required_coverage() {
    assert_eq!(decide(&[]), Decision::Incomplete);
    for result in [Proven, Refuted, Unknown, Bounded, Unsupported, NotRun] {
        let attempts = [result];
        assert_eq!(decide(&[advisory(&attempts)]), Decision::Incomplete);
        assert_pair(required(&[Proven]), advisory(&attempts), Decision::Pass);
        assert_pair(required(&[]), advisory(&attempts), Decision::Incomplete);
    }
}

#[test]
fn strict_exit_codes_and_wire_names_are_stable() {
    let proven = required(&[Proven]);
    for (decision, code, name) in [
        (decide(&[proven, proven]), 0, "pass"),
        (decide(&[required(&[Refuted])]), 1, "fail"),
        (decide(&[required(&[])]), 2, "incomplete"),
        (decide(&[required(&[InfrastructureError])]), 3, "error"),
    ] {
        assert_eq!(decision.exit_code(), code);
        assert_eq!(serde_json::to_value(decision).unwrap(), name);
    }
    for (outcome, name) in [
        (Proven, "proven"),
        (Bounded, "bounded"),
        (Refuted, "refuted"),
        (Unknown, "unknown"),
        (Unsupported, "unsupported"),
        (NotRun, "not_run"),
        (InfrastructureError, "infrastructure_error"),
    ] {
        assert_eq!(serde_json::to_value(outcome).unwrap(), name);
    }
}
