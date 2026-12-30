//! Only the decision and ordered claim facts enter the strategy policy.
//! Queries and model inputs remain in the underlying verification reports.
use crate::{
    policy::{Decision, Outcome},
    verify::Report,
};

pub(super) struct Assessment {
    pub decision: Decision,
    pub model_sha256: String,
    pub results: Vec<ResultRow>,
}

pub(super) struct ResultRow {
    pub id: String,
    pub approved: bool,
    pub outcome: Outcome,
}

impl From<&Report> for Assessment {
    fn from(report: &Report) -> Self {
        Self {
            decision: report.decision,
            model_sha256: report.model_sha256.clone(),
            results: report
                .results
                .iter()
                .map(|r| ResultRow {
                    id: r.requirement.id.clone(),
                    approved: r.requirement.approved,
                    outcome: r.outcome,
                })
                .collect(),
        }
    }
}

impl Assessment {
    // Even advisory findings must not disappear into an overall pass.
    pub fn complete(&self) -> bool {
        self.results
            .iter()
            .all(|r| r.approved && matches!(r.outcome, Outcome::Proven | Outcome::Refuted))
    }

    pub fn proven(&self) -> bool {
        !self.results.is_empty() && self.results.iter().all(|r| r.outcome == Outcome::Proven)
    }
}
