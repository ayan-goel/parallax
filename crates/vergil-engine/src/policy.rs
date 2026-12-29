//! Strict release decisions over evidence already bound to manifest entries.

use serde::Serialize;

/// A single attempt. Refutation requires a validated witness.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Proven,
    Bounded,
    Refuted,
    Unknown,
    Unsupported,
    NotRun,
    InfrastructureError,
}

/// A manifest entry with all attempts for its exact revision, encoding and assumptions.
/// Supply an empty slice for a missing result so the claim remains in scope.
#[derive(Clone, Copy, Debug)]
pub struct Claim<'a> {
    pub required: bool,
    pub approved: bool,
    pub attempts: &'a [Outcome],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Pass,
    Fail,
    Incomplete,
    Error,
}

impl Decision {
    /// Exit codes identify categories. Their numerical order differs from priority.
    pub fn exit_code(self) -> u8 {
        match self {
            Self::Pass => 0,
            Self::Fail => 1,
            Self::Incomplete => 2,
            Self::Error => 3,
        }
    }
}

/// Evaluate the complete manifest without mutating or discarding individual evidence.
#[must_use]
pub fn decide(claims: &[Claim<'_>]) -> Decision {
    let mut has_required = false;
    let mut incomplete = false;
    let mut violated = false;

    for claim in claims {
        let proven = claim.attempts.contains(&Outcome::Proven);
        let refuted = claim.attempts.contains(&Outcome::Refuted);

        // A broken run or contradictory evidence undermines trust even on advisory checks.
        // Only this highest-priority outcome can terminate the scan early.
        if claim.attempts.contains(&Outcome::InfrastructureError) || (proven && refuted) {
            return Decision::Error;
        }
        if claim.required {
            has_required = true;
            // INVARIANT: a proof resolves inconclusive attempts only within its own claim.
            // Draft results cannot authorize a release or establish an approved violation.
            incomplete |= !claim.approved || !proven;
            violated |= claim.approved && refuted;
        }
    }

    if violated {
        Decision::Fail
    } else if !has_required || incomplete {
        Decision::Incomplete
    } else {
        Decision::Pass
    }
}

#[cfg(test)]
mod tests;
