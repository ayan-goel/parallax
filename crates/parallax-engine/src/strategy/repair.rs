use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::json;

use super::{assessment::Assessment, limits, probe::Probe};
use crate::{
    eval::{evaluate, Evaluation},
    impact::Graph,
    ir::{Model, Requirement, Specification},
    policy::{Decision, Outcome},
    verify::{verify, Report},
};

#[derive(Debug, Serialize)]
pub struct Diagnosis {
    pub id: String,
    pub description: String,
    pub inputs: BTreeMap<String, String>,
    pub before: BTreeMap<String, Option<String>>,
    pub after: Option<BTreeMap<String, Option<String>>>,
    pub repaired: Option<bool>,
    /// Model bindings reached by the original obligation, including both
    /// branches. A dependency alone is not a claim of causation.
    pub dependencies: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct RepairReport {
    pub version: u32,
    pub target: &'static str,
    pub release_authority: bool,
    pub original: Report,
    pub replacement: Report,
    pub binding: Option<String>,
    pub location: Option<String>,
    pub diagnoses: Vec<Diagnosis>,
    pub exit_code: u8,
    pub diagnostic: Option<String>,
}

// Compare typed expressions. Whitespace and JSON object order are not edits.
// A renamed, reordered, added or removed binding changes the interface of the
// proposed patch and falls outside the one-expression repair protocol.
pub(super) fn edit(old: &Model, new: &Model) -> Option<(String, String)> {
    if old.version != new.version || old.bindings.len() != new.bindings.len() {
        return None;
    }
    let mut changed = None;
    for (i, (a, b)) in old.bindings.iter().zip(&new.bindings).enumerate() {
        if a.name != b.name {
            return None;
        }
        if json!(a.value) != json!(b.value) {
            if changed.is_some() {
                return None;
            }
            changed = Some((a.name.clone(), format!("/bindings/{i}/value")));
        }
    }
    changed
}

#[derive(Default)]
pub(super) struct Replay {
    pub diagnoses: Vec<Diagnosis>,
    challenged: BTreeSet<String>,
}

pub(super) fn diagnose<'a>(
    spec: &Specification,
    failures: impl IntoIterator<Item = (&'a Requirement, &'a Evaluation)>,
    old: &Model,
    new: Option<&Model>,
) -> Result<Replay, String> {
    let graph = Graph::validated(spec, old)?;
    let mut replay = Replay::default();
    for (req, witness) in failures {
        let point = new.and_then(|model| evaluate(spec, model, &witness.inputs).ok());
        let repaired = point.as_ref().map(|point| {
            // Fixing one violation can break another claim at this same input.
            // Preserve the per-witness diagnosis separately from the veto.
            for (id, check) in &point.checks {
                if crate::verify::violates(check) {
                    replay.challenged.insert(id.clone());
                }
            }
            let check = &point.checks[&req.id];
            check.when == Some(true) && check.assertion == Some(true)
        });
        let dependencies = graph
            .relevant(&req.id)
            .into_iter()
            .filter_map(|(name, _)| name.strip_prefix("model.").map(str::to_owned))
            .collect();
        replay.diagnoses.push(Diagnosis {
            id: req.id.clone(),
            description: req.description.clone(),
            inputs: witness.inputs.clone(),
            before: witness.outputs.clone(),
            after: point.map(|point| point.outputs),
            repaired,
            dependencies,
        });
    }
    Ok(replay)
}

pub(super) fn classify(
    original: &Assessment,
    replacement: &Assessment,
    replay: &Replay,
    single_edit: bool,
    original_probe: Option<&Probe>,
    replacement_probe: Option<&Probe>,
) -> (u8, Option<String>) {
    if original.decision == Decision::Error || replacement.decision == Decision::Error {
        return (3, Some("verification infrastructure error".into()));
    }
    for (old, new) in original.results.iter().zip(&replacement.results) {
        let unchanged = original.model_sha256 == replacement.model_sha256;
        let contradicted = matches!(
            (old.outcome, new.outcome),
            (Outcome::Refuted, Outcome::Proven) | (Outcome::Proven, Outcome::Refuted)
        );
        let failed_replay = new.outcome == Outcome::Proven && replay.challenged.contains(&new.id);
        if (unchanged && contradicted) || failed_replay {
            return (3, Some(format!("contradictory evidence for {}", old.id)));
        }
    }
    // An original feasibility sample can expose an error missed by all
    // original violations. A replacement sample can also refute a prior proof.
    if let Some(claim) = original_probe.and_then(|p| p.conflict(original)) {
        return (
            3,
            Some(format!(
                "replacement sample contradicts proof of original {claim}"
            )),
        );
    }
    if let Some(claim) = replacement_probe.and_then(|p| p.conflict(replacement)) {
        return (
            3,
            Some(format!(
                "original sample contradicts proof of replacement {claim}"
            )),
        );
    }
    if !single_edit {
        return (
            2,
            Some("change exactly one binding value without changing binding names or order".into()),
        );
    }
    if original.decision != Decision::Fail || !original.complete() {
        return (
            2,
            Some("need a required violation and approved, conclusive original claims".into()),
        );
    }
    if replacement.decision == Decision::Fail {
        return (
            1,
            Some("the proposed repair violates a required claim".into()),
        );
    }
    if replacement.decision != Decision::Pass
        || !replacement.complete()
        || !replacement.proven()
        || replay.diagnoses.is_empty()
        || replay.diagnoses.iter().any(|d| d.repaired != Some(true))
    {
        return (
            2,
            Some("require proof of every replacement claim and successful witness replay".into()),
        );
    }
    (0, None)
}

/// Check a proposed single-binding edit. The same specification bytes govern
/// both fresh runs, including claims unrelated to the original counterexample.
pub async fn repair(
    spec: &[u8],
    model: &[u8],
    replacement: &[u8],
    timeout_ms: u64,
) -> Result<RepairReport, String> {
    limits([spec, model, replacement])?;
    super::Baseline::check(spec, model, timeout_ms)
        .await?
        .repair(replacement)
        .await
}

impl super::Baseline<'_> {
    pub async fn repair(self, replacement: &[u8]) -> Result<RepairReport, String> {
        let Self {
            spec,
            model,
            timeout_ms,
            original,
        } = self;
        limits([spec, model, replacement])?;
        let candidate = verify(spec, replacement, timeout_ms).await?;
        // Invalid models already have a complete unsupported report. Keep that
        // evidence even when a structural comparison is impossible.
        let old = serde_json::from_slice::<Model>(model).ok();
        let new = serde_json::from_slice::<Model>(replacement).ok();
        let (binding, location) = old
            .as_ref()
            .zip(new.as_ref())
            .and_then(|(a, b)| edit(a, b))
            .unzip();
        let replay = match old {
            Some(old) if original.solver_version.is_some() => {
                let manifest = serde_json::from_slice(spec).map_err(|e| e.to_string())?;
                let failures = original
                    .results
                    .iter()
                    .filter(|r| r.outcome == Outcome::Refuted)
                    .map(|r| {
                        r.witness
                            .as_ref()
                            .map(|w| (&r.requirement, w))
                            .ok_or("missing original witness")
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                diagnose(&manifest, failures, &old, new.as_ref())?
            }
            _ => Replay::default(),
        };
        let (exit_code, diagnostic) = classify(
            &Assessment::from(&original),
            &Assessment::from(&candidate),
            &replay,
            binding.is_some(),
            Probe::live(spec, model, &original, &candidate)?.as_ref(),
            Probe::live(spec, replacement, &candidate, &original)?.as_ref(),
        );
        Ok(RepairReport {
            version: 1,
            target: "model_repair",
            release_authority: false,
            original,
            replacement: candidate,
            binding,
            location,
            diagnoses: replay.diagnoses,
            exit_code,
            diagnostic,
        })
    }
}
