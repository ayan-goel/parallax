//! Validate a concrete assignment against the other half of a case split.
//! Both stages share their model, ordered input domain and output interface.
use super::assessment::Assessment;
use crate::{
    compile::compile,
    eval::replay,
    ir::{Model, Program, Specification},
    policy::Outcome,
    verify::{violates, Report},
};
use std::collections::BTreeSet;

pub(super) struct Probe {
    spec: Specification,
    program: Program,
    challenged: BTreeSet<String>,
}

impl Probe {
    pub(super) fn new(spec: &[u8], model: &[u8]) -> Result<Self, String> {
        let spec: Specification = serde_json::from_slice(spec).map_err(|e| e.to_string())?;
        let model: Model = serde_json::from_slice(model).map_err(|e| e.to_string())?;
        let program = compile(&spec, &model)?;
        Ok(Self {
            spec,
            program,
            challenged: BTreeSet::new(),
        })
    }

    pub(super) fn observe(&mut self, assignment: &[String]) {
        // An invalid assignment cannot be used as contrary evidence. Its
        // source query still retains the ordinary inconclusive/error outcome.
        if let Ok(point) = replay(&self.spec, &self.program, assignment) {
            for (id, check) in point.checks {
                if violates(&check) {
                    self.challenged.insert(id);
                }
            }
        }
    }

    pub(super) fn live(
        spec: &[u8],
        model: &[u8],
        own: &Report,
        other: &Report,
    ) -> Result<Option<Self>, String> {
        // Preserve the original unsupported diagnostics if there is no proof
        // to challenge, including a manifest that could not be compiled.
        if !own.results.iter().any(|f| f.outcome == Outcome::Proven) {
            return Ok(None);
        }
        let mut probe = Self::new(spec, model)?;
        for query in other.results.iter().flat_map(|row| &row.queries) {
            if let Some(values) = &query.assignment {
                probe.observe(values);
            }
        }
        Ok(Some(probe))
    }

    pub(super) fn conflict<'a>(&self, results: &'a Assessment) -> Option<&'a str> {
        results
            .results
            .iter()
            .find(|r| r.outcome == Outcome::Proven && self.challenged.contains(&r.id))
            .map(|r| r.id.as_str())
    }
}
