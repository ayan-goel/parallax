//! Remove loops in one concrete history while preserving the failing step.
use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{json, Value};

use super::{prepare, Prepared, Step, Trace};

/// Event numbers are one-based, with zero reserved for a reset failure.
/// This is a diagnostic over one history, never a universal proof.
#[derive(Serialize)]
pub struct Reduction {
    pub version: u32,
    pub target: &'static str,
    pub release_authority: bool,
    pub status: &'static str,
    pub exit_code: u8,
    pub original: Trace,
    pub failure_event: Option<usize>,
    pub kept_events: Vec<usize>,
    pub history: Option<Value>,
    pub reduced: Option<Trace>,
}

fn failed(step: &Step) -> bool {
    step.post_invariant == Some(false) || !step.violated.is_empty()
}

// Each observed transition is a possible edge only at its original position.
// A shorter prefix to an identical state dominates longer prefixes from here
// on, since all future selected events and constants are fixed.
fn path(prepared: &Prepared, trace: &Trace, failure: usize) -> Vec<usize> {
    if failure == 0 {
        return Vec::new();
    }
    let mut best = BTreeMap::new();
    let state = |step: &Step| {
        prepared
            .state_names
            .iter()
            .map(|name| step.evaluation.inputs[name].clone())
            .collect::<Vec<_>>()
    };
    best.insert(state(&trace.steps[0]), Vec::new());
    for pair in trace.steps[..failure].windows(2) {
        let mut prefix = best[&state(&pair[0])].clone();
        prefix.push(pair[0].index);
        let next = state(&pair[1]);
        // Keep the first path encountered on ties. Only earlier events may
        // lead to the failure, even when later states have identical values.
        if best.get(&next).is_none_or(|old| old.len() > prefix.len()) {
            best.insert(next, prefix);
        }
    }
    let mut kept = best
        .remove(&state(&trace.steps[failure - 1]))
        .expect("original prefix reaches failure");
    kept.push(failure);
    kept
}

/// Reproduce the earliest required violation or invariant failure with the
/// fewest original transitions preserving each retained transition's inputs.
/// Other subsequences or different assignments may yield shorter failures.
pub fn reduce(
    spec: &[u8],
    model: &[u8],
    system: &[u8],
    history: &[u8],
) -> Result<Reduction, String> {
    if history.len() > 1024 * 1024 {
        return Err("trace inputs may not exceed 1 MiB each".into());
    }
    let prepared = prepare(spec, model, system, || {
        serde_json::from_slice(history).map_err(|e| format!("invalid history: {e}"))
    })?;
    let original = prepared.run(history, Vec::new(), 0..prepared.history.events.len())?;
    let mut result = Reduction {
        version: 1,
        target: "trace_reduction",
        release_authority: false,
        status: "no_failure",
        exit_code: 0,
        original,
        failure_event: None,
        kept_events: vec![],
        history: None,
        reduced: None,
    };
    let original = &result.original;
    // Never remove a step to conceal a previously unresolved guard or state.
    if original.stopped_reason.is_some()
        || original.unresolved_required != 0
        || original.initial_invariant.is_none()
        || original.steps.iter().any(|s| s.post_invariant.is_none())
    {
        result.status = "incomplete";
        result.exit_code = 2;
        return Ok(result);
    }
    let failure = if original.initial_invariant == Some(false) {
        0
    } else if let Some(step) = original.steps.iter().find(|s| failed(s)) {
        step.index
    } else {
        return Ok(result);
    };
    let kept = path(&prepared, original, failure);
    let events: Vec<_> = kept
        .iter()
        .map(|i| &prepared.history.events[i - 1].0)
        .collect();
    let history = json!({"constants":prepared.history.constants.0,"events":events});
    let bytes = serde_json::to_vec(&history).map_err(|e| e.to_string())?;
    // Replay from reset through the public trace path. Re-parsing the compact
    // history catches both reconstruction errors and accidental input changes.
    let reduced = super::trace(spec, model, system, &bytes)?;
    if reduced.steps.len() != kept.len()
        || reduced.initial_state != original.initial_state
        || reduced.initial_invariant != original.initial_invariant
        || reduced.steps.iter().zip(&kept).any(|(actual, &index)| {
            let expected = &original.steps[index - 1];
            actual.violated != expected.violated
                || actual.unresolved != expected.unresolved
                || actual.post_invariant != expected.post_invariant
                || actual.evaluation != expected.evaluation
        })
    {
        result.exit_code = 3;
        result.status = "replay_mismatch";
        return Ok(result);
    }
    result.status = "reproduced";
    result.failure_event = Some(failure);
    result.kept_events = kept;
    result.history = Some(history);
    result.reduced = Some(reduced);
    Ok(result)
}
