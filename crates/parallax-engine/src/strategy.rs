//! Check proposed case splits and model edits against a frozen manifest.
//! These diagnostics never change the original verification decision.

mod repair;
mod split;

pub use repair::{repair, Diagnosis, RepairReport};
pub use split::{split, SplitReport};

use crate::{policy::Outcome, verify::Report};

/// One immutable input pair and its original, freshly checked report. Advice
/// and follow-up checks must see the same attempt, including the same witness.
pub struct Baseline<'a> {
    spec: &'a [u8],
    model: &'a [u8],
    timeout_ms: u64,
    original: Report,
}

impl<'a> Baseline<'a> {
    pub async fn check(spec: &'a [u8], model: &'a [u8], timeout_ms: u64) -> Result<Self, String> {
        limits([spec, model, &[]])?;
        let original = crate::verify::verify(spec, model, timeout_ms).await?;
        Ok(Self {
            spec,
            model,
            timeout_ms,
            original,
        })
    }

    pub fn report(&self) -> &Report {
        &self.original
    }
}

fn limits(inputs: [&[u8]; 3]) -> Result<(), String> {
    if inputs.iter().any(|input| input.len() > 1024 * 1024) {
        return Err("each strategy input must be at most 1 MiB".into());
    }
    Ok(())
}

// Even an advisory or unapproved finding must not disappear into an overall
// pass when evaluating a proposed strategy.
fn complete(report: &Report) -> bool {
    report
        .results
        .iter()
        .all(|r| r.requirement.approved && matches!(r.outcome, Outcome::Proven | Outcome::Refuted))
}

fn proven(report: &Report) -> bool {
    !report.results.is_empty() && report.results.iter().all(|r| r.outcome == Outcome::Proven)
}

#[cfg(test)]
mod tests;
