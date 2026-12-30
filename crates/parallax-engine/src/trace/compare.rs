//! Compare one complete event history, independent of solver witness choice.
use super::{trace, Trace};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
pub struct Change {
    pub event: usize,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// Reset is event zero. Each output retains its own first change because a
/// newly divergent state can affect an external observation many events later.
#[derive(Serialize)]
pub struct Comparison {
    pub version: u32,
    pub target: &'static str,
    pub release_authority: bool,
    pub exit_code: u8,
    pub status: &'static str,
    pub first_difference: Option<usize>,
    pub first_output_changes: BTreeMap<String, Change>,
    pub original_failure: Option<usize>,
    pub replacement_failure: Option<usize>,
    pub original: Trace,
    pub replacement: Trace,
}

fn first_failure(run: &Trace) -> Option<usize> {
    if run.initial_invariant == Some(false) {
        return Some(0);
    }
    run.steps
        .iter()
        .find(|s| !s.violated.is_empty() || s.post_invariant == Some(false))
        .map(|s| s.index)
}

fn incomplete(run: &Trace) -> bool {
    run.stopped_reason.is_some()
        || run.unresolved_required != 0
        || run.initial_invariant.is_none()
        || run.steps.iter().any(|s| s.post_invariant.is_none())
}

/// Replay both models from their own reset. A completed comparison can
/// demonstrate a changed outcome only for the supplied history.
pub fn compare(
    spec: &[u8],
    model: &[u8],
    replacement: &[u8],
    system: &[u8],
    history: &[u8],
) -> Result<Comparison, String> {
    let original = trace(spec, model, system, history).map_err(|e| format!("original: {e}"))?;
    let replacement =
        trace(spec, replacement, system, history).map_err(|e| format!("replacement: {e}"))?;
    let mut changes = BTreeMap::new();
    for (name, old) in &original.initial_state {
        let new = &replacement.initial_state[name];
        if old != new {
            changes.insert(
                format!("initial_{name}"),
                Change {
                    event: 0,
                    before: Some(old.clone()),
                    after: Some(new.clone()),
                },
            );
        }
    }
    // Compare only events observed on both sides. A stopped trace cannot
    // supply a default value for later outputs or support a cleared failure.
    for (old, new) in original.steps.iter().zip(&replacement.steps) {
        for (name, before) in &old.evaluation.outputs {
            let after = &new.evaluation.outputs[name];
            if before != after && !changes.contains_key(name) {
                changes.insert(
                    name.clone(),
                    Change {
                        event: old.index,
                        before: before.clone(),
                        after: after.clone(),
                    },
                );
            }
        }
    }
    let original_failure = first_failure(&original);
    let replacement_failure = first_failure(&replacement);
    let (status, exit_code) = if incomplete(&original) || incomplete(&replacement) {
        ("incomplete", 2)
    } else {
        let status = match (original_failure, replacement_failure) {
            (Some(_), Some(_)) => "both_failed",
            (Some(_), None) => "original_only_failed",
            (None, Some(_)) => "replacement_only_failed",
            (None, None) => "neither_failed",
        };
        (status, 0)
    };
    Ok(Comparison {
        version: 1,
        target: "trace_comparison",
        release_authority: false,
        exit_code,
        status,
        first_difference: changes.values().map(|c| c.event).min(),
        first_output_changes: changes,
        original_failure,
        replacement_failure,
        original,
        replacement,
    })
}
