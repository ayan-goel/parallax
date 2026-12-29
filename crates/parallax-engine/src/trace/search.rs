//! Enumerate concrete histories from reset, shortest first. No solver or release authority.
use serde::Serialize;
use serde_json::{json, Value};

use super::{digest, trace, History, Trace};

const LIMIT: usize = 4096;
const MAX_DEPTH: usize = 16;
const MAX_EVENTS: usize = 16;

#[derive(Debug, Serialize)]
pub struct Search {
    pub version: u32,
    pub target: &'static str,
    pub release_authority: bool,
    pub spec_sha256: String,
    pub model_sha256: String,
    pub system_sha256: String,
    pub alphabet_sha256: String,
    pub depth: usize,
    pub alphabet_size: usize,
    pub histories_planned: usize,
    pub histories_checked: usize,
    pub status: &'static str,
    pub exit_code: u8,
    pub history: Option<Value>,
    pub trace: Option<Trace>,
}

// The empty word counts. Reject the whole request before reporting any result,
// even when a counterexample could have been found on the first event.
fn count(width: usize, depth: usize) -> Result<usize, String> {
    if !(1..=MAX_EVENTS).contains(&width) || depth > MAX_DEPTH {
        return Err("search requires 1 to 16 alphabet entries and depth 0 to 16".into());
    }
    let mut total = 1;
    for _ in 0..depth {
        total = 1 + width * total;
        if total > LIMIT {
            return Err("search exceeds 4096 histories including reset".into());
        }
    }
    Ok(total)
}

/// A trace may record violations as well as a failed evaluation. Retain both
/// and never claim minimality across an unresolved prefix.
fn classify(run: &Trace) -> Option<(&'static str, u8)> {
    if run.stopped_reason.is_some()
        || run.unresolved_required > 0
        || run.initial_invariant.is_none()
        || run.steps.iter().any(|s| s.post_invariant.is_none())
    {
        return Some(("incomplete", 2));
    }
    if run.initial_invariant == Some(false)
        || run.required_violations > 0
        || run.steps.iter().any(|s| s.post_invariant == Some(false))
    {
        return Some(("found", 0));
    }
    None
}

/// The alphabet uses the trace input shape. Its events are alternatives with
/// replacement. Input order breaks ties between equal-length witnesses.
pub fn search(
    spec: &[u8],
    model: &[u8],
    system: &[u8],
    alphabet: &[u8],
    depth: usize,
) -> Result<Search, String> {
    if alphabet.len() > 1024 * 1024 {
        return Err("search alphabet exceeds 1 MiB".into());
    }
    let choices: History =
        serde_json::from_slice(alphabet).map_err(|e| format!("invalid search alphabet: {e}"))?;
    let width = choices.events.len();
    let histories_planned = count(width, depth)?;
    // Use the same parser and prevalidation as ordinary replay. Validate even
    // the last choice before returning an early witness. This validation run
    // is outside the enumeration and its observations do not count.
    trace(spec, model, system, alphabet)?;
    let mut report = Search {
        version: 1,
        target: "bounded_search",
        release_authority: false,
        spec_sha256: digest(spec),
        model_sha256: digest(model),
        system_sha256: digest(system),
        alphabet_sha256: digest(alphabet),
        depth,
        alphabet_size: width,
        histories_planned,
        histories_checked: 0,
        status: "exhausted",
        exit_code: 0,
        history: None,
        trace: None,
    };
    let mut words = 1;
    for length in 0..=depth {
        for ordinal in 0..words {
            // Decode a fixed-width base-N word. Never store a frontier of traces.
            let mut n = ordinal;
            let mut events = Vec::with_capacity(length);
            for _ in 0..length {
                events.push(&choices.events[n % width].0);
                n /= width;
            }
            events.reverse();
            let history = json!({"constants":choices.constants.0,"events":events});
            let bytes = serde_json::to_vec(&history).map_err(|e| e.to_string())?;
            let run = trace(spec, model, system, &bytes)?;
            report.histories_checked += 1;
            if let Some((status, exit)) = classify(&run) {
                report.status = status;
                report.exit_code = exit;
                report.history = Some(history);
                report.trace = Some(run);
                return Ok(report);
            }
        }
        words *= width;
    }
    Ok(report)
}
