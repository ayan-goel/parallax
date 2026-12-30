//! Check proposed case splits and model edits against a frozen manifest.
//! These diagnostics never change the original verification decision.

mod assessment;
pub mod evidence;
mod probe;
mod repair;
mod split;

pub use repair::{repair, Diagnosis, RepairReport};
pub use split::{split, SplitReport};

use crate::verify::Report;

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

#[cfg(test)]
mod tests;
