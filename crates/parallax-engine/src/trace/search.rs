//! Enumerate concrete histories from reset, shortest first. No solver or release authority.
use serde::Serialize;
use serde_json::Value;

use super::{digest, prepare, History, Trace, Values};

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

// Serialize directly from the validated choices. Keep the compact JSON field
// order used by trace so the digest identifies exactly the reported history.
#[derive(Serialize)]
struct Word<'a> {
    constants: &'a Values,
    events: Vec<&'a Values>,
}

fn common_prefix(previous: &[usize], current: &[usize]) -> usize {
    previous
        .iter()
        .zip(current)
        .take_while(|(a, b)| a == b)
        .count()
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
    // Count before compiling. Prepare every event, including unvisited choices.
    let prepared = prepare(spec, model, system, || Ok(choices))?;
    let choices = &prepared.history;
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
    // Keep at most the preceding clean trace. Reuse follows literal event
    // positions, never inferred state equivalence or an outcome from a sibling.
    let mut previous = Vec::new();
    let mut steps = Vec::new();
    let mut words = 1;
    for length in 0..=depth {
        for ordinal in 0..words {
            // Decode a fixed-width base-N word. Never store a frontier of traces.
            let mut n = ordinal;
            let mut positions = Vec::with_capacity(length);
            for _ in 0..length {
                positions.push(n % width);
                n /= width;
            }
            positions.reverse();
            let history = Word {
                constants: &choices.constants.0,
                events: positions.iter().map(|&i| &choices.events[i].0).collect(),
            };
            let bytes = serde_json::to_vec(&history).map_err(|e| e.to_string())?;
            let shared = common_prefix(&previous, &positions);
            steps.truncate(shared);
            let run = prepared.run(&bytes, steps, positions[shared..].iter().copied())?;
            report.histories_checked += 1;
            if let Some((status, exit)) = classify(&run) {
                report.status = status;
                report.exit_code = exit;
                report.history = Some(serde_json::to_value(history).map_err(|e| e.to_string())?);
                report.trace = Some(run);
                return Ok(report);
            }
            // No unresolved or failing step can enter the next word, so all
            // retained counts are zero and each step has a defined successor.
            previous = positions;
            steps = run.steps;
        }
        words *= width;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::common_prefix;

    #[test]
    fn only_identical_event_positions_can_be_retained() {
        assert_eq!(common_prefix(&[], &[1]), 0);
        assert_eq!(common_prefix(&[1, 0, 1], &[1, 0, 0]), 2);
        assert_eq!(common_prefix(&[1, 1], &[0, 0, 0]), 0);
        assert_eq!(common_prefix(&[0, 0], &[0, 0, 0]), 2);
    }

    #[test]
    fn depth_five_only_replays_the_changed_suffix_across_four_choices() {
        let mut previous = Vec::new();
        let mut replayed = 0;
        let mut total = 0;
        for depth in 0..=5 {
            for index in 0..4_usize.pow(depth) {
                let word: Vec<_> = (0..depth)
                    .rev()
                    .map(|i| (index / 4_usize.pow(i)) % 4)
                    .collect();
                replayed += word.len() - common_prefix(&previous, &word);
                total += word.len();
                previous = word;
            }
        }
        assert_eq!((replayed, total), (1812, 6372));
    }
}
