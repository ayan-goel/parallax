//! Reconstruct both source checks before compiling any cross-revision samples.
use crate::{replay_evidence::reconstruct, Comparison, Decision, SourceAudit, Specification};
use std::collections::BTreeSet;

use super::{replay_points, Witness};

/// The caller selects both source versions independently of the saved proofs.
pub struct Attempt<'a> {
    pub candidate: &'a [u8],
    pub report: &'a [u8],
}

/// Diagnostic replay of a failed comparison followed by an attempted repair.
/// No part of this result can authorize release or authenticate an author.
pub struct RepairAudit {
    pub original: SourceAudit,
    pub replacement: Option<SourceAudit>,
    pub witnesses: Vec<Witness>,
    pub diagnostic: Option<String>,
    pub exit_code: u8,
}

/// Audit each comparison and run the original violations on the edited pair.
/// A conclusive failing replacement is eligible for successful replay.
pub async fn audit(
    spec: &[u8],
    base: &[u8],
    before: Attempt<'_>,
    after: Attempt<'_>,
    timeout_ms: u64,
) -> RepairAudit {
    // The two reports can have identical saved samples while a fresh query
    // exposes a new point. Keep unique inputs only until both audits pass.
    let mut observations = BTreeSet::new();
    let mut collect = |values: &[String]| {
        observations.insert(values.to_vec());
    };
    let (original, old) = reconstruct(
        before.report,
        spec,
        base,
        before.candidate,
        timeout_ms,
        &mut collect,
    )
    .await;
    let mut result = RepairAudit {
        exit_code: original.exit_code,
        original,
        replacement: None,
        witnesses: vec![],
        diagnostic: None,
    };
    let Some(old) = old else {
        result.diagnostic = Some("original comparison did not replay".into());
        return result;
    };
    if old.decision != Decision::Fail {
        result.exit_code = 2;
        result.diagnostic = Some("expected an original violation".into());
        return result;
    }
    let (replacement, new) = reconstruct(
        after.report,
        spec,
        base,
        after.candidate,
        timeout_ms,
        &mut collect,
    )
    .await;
    result.exit_code = replacement.exit_code;
    result.replacement = Some(replacement);
    let Some(new) = new else {
        result.diagnostic = Some("replacement comparison did not replay".into());
        return result;
    };
    if old.frontend_version != new.frontend_version {
        result.exit_code = 2;
        result.diagnostic = Some("Rust frontend changed during repair".into());
        return result;
    }

    // Both claims and the edited bytes have already passed independent replay.
    // A new contradiction or inability to execute the batch is a tool failure.
    match batch(spec, base, after.candidate, &old, &new, observations).await {
        Ok(witnesses) => result.witnesses = witnesses,
        Err(reason) => {
            result.exit_code = 3;
            result.diagnostic = Some(reason);
        }
    }
    result
}

async fn batch(
    spec_bytes: &[u8],
    base: &[u8],
    edited: &[u8],
    old: &Comparison,
    new: &Comparison,
    observations: BTreeSet<Vec<String>>,
) -> Result<Vec<Witness>, String> {
    let spec: Specification = serde_json::from_slice(spec_bytes).map_err(|e| e.to_string())?;
    let mut pair = Comparison::new(&spec, spec_bytes, base, edited);
    pair.frontend_version = new.frontend_version;
    let (base, candidate, _) = pair.lower(&spec, base, edited)?;
    replay_points(&spec, &base, &candidate, old, new, observations).await
}
