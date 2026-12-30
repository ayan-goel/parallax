//! Replay the original counterexamples after a proposed restricted Rust edit.
//! A single concrete observation can contradict a proof but cannot establish one.

pub mod audit;

use std::collections::{BTreeMap, BTreeSet};

use parallax_engine::{
    eval::{evaluate, Evaluation},
    ir::{Model, Specification},
    policy::{Decision, Outcome},
    verify::Report,
};
use serde::Serialize;

use crate::{compiler, digest, Comparison, Replay, FRONTEND};

/// Each observed pair is ordered by baseline then candidate.
#[derive(Debug, Serialize)]
pub struct Witness {
    pub id: String,
    pub inputs: BTreeMap<String, String>,
    pub original: [u64; 2],
    pub replacement: [u64; 2],
    /// True only for an active, satisfied assertion at this exact assignment.
    pub resolved: bool,
}

fn checked_run<'a>(run: &'a Comparison, spec: &Specification) -> Result<&'a Report, String> {
    let model = run.model.as_ref().ok_or("missing source model")?;
    let report = run.report.as_ref().ok_or("missing solver report")?;
    if run.frontend_version != FRONTEND
        || report.spec_sha256 != run.spec_sha256
        || report.model_sha256 != digest(&serde_json::to_vec(model).map_err(|e| e.to_string())?)
        || run.results.len() != spec.requirements.len()
        || report.results.len() != run.results.len()
    {
        return Err("comparison metadata differs from verified inputs".into());
    }
    for ((req, result), finding) in spec
        .requirements
        .iter()
        .zip(&run.results)
        .zip(&report.results)
    {
        if req.id != result.id
            || req.revision != result.revision
            || req.required != result.required
            || req.approved != result.approved
            || result.id != finding.requirement.id
            || result.outcome != finding.outcome
            || !matches!(result.outcome, Outcome::Proven | Outcome::Refuted)
        {
            return Err("incomplete or inconsistent comparison results".into());
        }
    }
    Ok(report)
}

fn observed(spec: &Specification, point: &Evaluation) -> Result<[u64; 2], String> {
    let mut values = [0; 2];
    for (output, value) in spec.outputs.iter().zip(&mut values) {
        *value = point.outputs[&output.name]
            .as_deref()
            .ok_or("undefined source output")?
            .parse()
            .map_err(|_| "non-u64 source output")?;
    }
    Ok(values)
}

fn check_proofs(run: &Comparison, point: &Evaluation) -> Result<(), String> {
    // A single admitted counterexample overrides a proof for any claim.
    for row in &run.results {
        let check = &point.checks[&row.id];
        if row.outcome == Outcome::Proven
            && (check.when.is_none() || check.when == Some(true) && check.assertion != Some(true))
        {
            return Err(format!("concrete input contradicts proof of {}", row.id));
        }
    }
    Ok(())
}

/// Check the original compiled violation assignments on an edited candidate.
/// Both comparisons must be fresh results from `compare` with the same spec and
/// baseline. The caller retains the original source. For saved evidence use
/// [`crate::audit_source`]. Fail on compiler drift, missing observations or contradicted proofs.
pub async fn replay_violations(
    spec_bytes: &[u8],
    base: &[u8],
    candidate: &[u8],
    original: &Comparison,
    replacement: &Comparison,
) -> Result<Vec<Witness>, String> {
    let spec: Specification = serde_json::from_slice(spec_bytes).map_err(|e| e.to_string())?;
    let mut fresh = Comparison::new(&spec, spec_bytes, base, candidate);
    if original.spec_sha256 != fresh.spec_sha256
        || replacement.spec_sha256 != fresh.spec_sha256
        || original.base.sha256 != fresh.base.sha256
        || replacement.base.sha256 != fresh.base.sha256
        || replacement.candidate.sha256 != fresh.candidate.sha256
    {
        return Err("repair input digest mismatch".into());
    }
    // checked_run requires every outcome to be proven or refuted, even
    // when a missing approval prevents the replacement from passing policy.
    if original.decision != Decision::Fail || replacement.decision == Decision::Error {
        return Err("expected an original failure and conclusive replacement".into());
    }
    let original_report = checked_run(original, &spec)?;
    let replacement_report = checked_run(replacement, &spec)?;
    let (base, candidate, lowered) = fresh.lower(&spec, base, candidate)?;
    if digest(&serde_json::to_vec(&lowered).map_err(|e| e.to_string())?)
        != replacement_report.model_sha256
    {
        return Err("repair model differs from edited source".into());
    }

    if replacement_report.solver_version != original_report.solver_version
        || replacement_report.timeout_ms != original_report.timeout_ms
    {
        return Err("solver settings changed during repair".into());
    }
    let failures = original_report
        .results
        .iter()
        .filter(|row| row.outcome == Outcome::Refuted);
    let mut points = original.replays.iter().filter(|r| r.purpose == "violation");

    for failure in failures {
        let point = points.next().ok_or("missing original compiled witness")?;
        if point.id != failure.requirement.id
            || failure.witness.as_ref().map(|w| &w.inputs) != Some(&point.inputs)
        {
            return Err("original witness ID or inputs differ from model report".into());
        }
    }
    if points.next().is_some() {
        return Err("unexpected number of original violation samples".into());
    }
    let samples = original_report
        .results
        .iter()
        .chain(&replacement_report.results)
        .flat_map(|row| &row.queries)
        .filter_map(|q| q.assignment.clone())
        .collect();
    replay_points(&spec, &base, &candidate, original, replacement, samples).await
}

// Both entry paths validate the complete source reports before using this
// shared batch. Only normalized original violations enter the compiler.
async fn replay_points(
    spec: &Specification,
    base: &compiler::Unit,
    candidate: &compiler::Unit,
    original: &Comparison,
    replacement: &Comparison,
    observations: BTreeSet<Vec<String>>,
) -> Result<Vec<Witness>, String> {
    let old = original.model.as_ref().ok_or("missing original model")?;
    let new = replacement
        .model
        .as_ref()
        .ok_or("missing replacement model")?;
    let mut batch = Vec::new();
    let mut args = Vec::new();
    for point in original.replays.iter().filter(|r| r.purpose == "violation") {
        let after = evaluate(spec, new, &point.inputs)?;
        validate_original(spec, old, original, point)?;
        // Use the interpreter's normalized argument values in declaration order.
        args.push(
            spec.inputs
                .iter()
                .map(|f| after.inputs[&f.name].clone())
                .collect(),
        );
        batch.push((point, after));
    }
    if batch.is_empty() {
        return Err("unexpected number of original violation samples".into());
    }

    let (build, outputs) = compiler::observe(base, candidate, &args).await?;
    for run in [original, replacement] {
        let expected = run.compiler.as_ref().ok_or("missing compiler identity")?;
        if build.version != expected.version || build.flags != expected.flags {
            return Err("compiler identity changed during repair".into());
        }
    }
    let mut witnesses = Vec::new();
    for ((before, after), pair) in batch.into_iter().zip(outputs) {
        if pair != observed(spec, &after)? || pair[0] != before.observed[0] {
            return Err("compiled repair differs from model or original baseline".into());
        }
        check_proofs(replacement, &after)?;
        let check = &after.checks[&before.id];
        witnesses.push(Witness {
            id: before.id.clone(),
            inputs: after.inputs,
            original: before.observed,
            replacement: pair,
            resolved: check.when == Some(true) && check.assertion == Some(true),
        });
    }
    // A successful replay of the old failures cannot excuse a proof that
    // contradicts another sample. Recompute both sides under their own models.
    for assignment in observations {
        if assignment.len() != spec.inputs.len() {
            return Err("unexpected repair input count".into());
        }
        let inputs = spec
            .inputs
            .iter()
            .map(|f| f.name.clone())
            .zip(assignment)
            .collect();
        check_proofs(original, &evaluate(spec, old, &inputs)?)?;
        check_proofs(replacement, &evaluate(spec, new, &inputs)?)?;
    }
    Ok(witnesses)
}

fn validate_original(
    spec: &Specification,
    old: &Model,
    original: &Comparison,
    point: &Replay,
) -> Result<(), String> {
    let before = evaluate(spec, old, &point.inputs)?;
    let check = &before.checks[&point.id];
    if check.when != Some(true)
        || check.assertion == Some(true)
        || point.expected != point.observed
        || point.observed != observed(spec, &before)?
    {
        return Err("original violation does not reproduce".into());
    }
    check_proofs(original, &before)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare;

    const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");
    const BASE: &[u8] = include_bytes!("../../../examples/fees/before.rs");
    const GOOD: &[u8] = include_bytes!("../../../examples/fees/after.rs");
    const BAD: &str = include_str!("../../../examples/fees/threshold.rs");

    async fn run(candidate: &[u8]) -> Comparison {
        compare(SPEC, BASE, candidate, 5000).await.unwrap()
    }

    #[tokio::test]
    async fn batch_rechecks_every_violation_and_preserves_the_frozen_baseline() {
        let wrong = BAD.replace(">=", "<");
        let original = run(wrong.as_bytes()).await;
        let mut replacement = run(GOOD).await;
        let witnesses = replay_violations(SPEC, BASE, GOOD, &original, &replacement)
            .await
            .unwrap();
        assert_eq!(
            witnesses.iter().map(|w| w.id.as_str()).collect::<Vec<_>>(),
            ["FEE-01", "FEE-02"]
        );
        for w in &witnesses {
            assert!(w.resolved);
            assert_eq!(w.original[0], w.replacement[0]);
            assert_ne!(w.original[1], w.replacement[1]);
        }
        for (spec, base, candidate) in [
            ([SPEC, b" "].concat().as_slice(), BASE, GOOD),
            (SPEC, GOOD, GOOD),
            (SPEC, BASE, BASE),
        ] {
            assert!(
                replay_violations(spec, base, candidate, &original, &replacement)
                    .await
                    .is_err()
            );
        }
        replacement.report.as_mut().unwrap().timeout_ms += 1;
        let error = replay_violations(SPEC, BASE, GOOD, &original, &replacement)
            .await
            .unwrap_err();
        assert!(error.contains("solver settings changed"));
    }

    #[tokio::test]
    async fn an_unknown_claim_still_prevents_compiled_replay() {
        let original = run(BAD.as_bytes()).await;
        let mut replacement = run(GOOD).await;
        replacement.results[1].outcome = Outcome::Unknown;
        let report = replacement.report.as_mut().unwrap();
        report.results[1].outcome = Outcome::Unknown;
        report.decision = Decision::Incomplete;
        report.exit_code = 2;
        let error = replay_violations(SPEC, BASE, GOOD, &original, &replacement.finish())
            .await
            .unwrap_err();
        assert!(error.contains("incomplete or inconsistent comparison results"));
    }

    #[tokio::test]
    async fn unresolved_witness_is_returned_unless_it_contradicts_a_proof() {
        let mut original = run(BAD.as_bytes()).await;
        let wrong = BAD.replace(">=", "==");
        let mut replacement = run(wrong.as_bytes()).await;
        let replay = replay_violations(SPEC, BASE, wrong.as_bytes(), &original, &replacement)
            .await
            .unwrap();
        assert_eq!(replay.len(), 1);
        assert!(!replay[0].resolved);
        assert_eq!(replay[0].replacement, replay[0].original);
        replacement.results[0].outcome = Outcome::Proven;
        replacement.report.as_mut().unwrap().results[0].outcome = Outcome::Proven;
        let error = replay_violations(SPEC, BASE, wrong.as_bytes(), &original, &replacement)
            .await
            .unwrap_err();
        assert!(error.contains("contradicts proof of FEE-01"), "{error}");
        original.replays.retain(|r| r.purpose != "violation");
        let error = replay_violations(SPEC, BASE, wrong.as_bytes(), &original, &replacement)
            .await
            .unwrap_err();
        assert!(error.contains("missing original compiled witness"));
    }
}
