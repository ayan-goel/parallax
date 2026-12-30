use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use crate::{
    eval::{replay, Observation},
    ir::Goal,
    solver::{self, Answer},
};
use serde::Serialize;

use super::pair::Pair;

#[derive(Debug, Serialize)]
pub struct ReviewCheck {
    pub purpose: &'static str,
    pub status: &'static str,
    pub reason: Option<String>,
    pub witness: Option<Witness>,
    pub suffix: String,
    pub elapsed_ms: u128,
    pub assignment: Option<Vec<String>>,
}

/// Outputs are symbolic contract observations, not executions of a calculation.
#[derive(Debug, Serialize)]
pub struct Witness {
    pub inputs: BTreeMap<String, String>,
    pub outputs: BTreeMap<String, Option<String>>,
    pub before: Observation,
    pub after: Observation,
}

#[derive(Clone, Copy)]
pub(super) enum Question {
    Undefined,
    Coverage,
    Assertion,
}

impl Question {
    fn predicate(self, old: Goal, new: Goal) -> (&'static str, String) {
        let Goal {
            when: w,
            assertion: a,
        } = old;
        let Goal {
            when: x,
            assertion: b,
        } = new;
        let common = format!("ok{w} v{w} ok{x}");
        match self {
            Self::Undefined => ("undefined_guard", format!("(or (not ok{w}) (not ok{x}))")),
            Self::Coverage => ("lost_coverage", format!("(and {common} (not v{x}))")),
            // Under v1 semantics an undefined assertion fails a true guard.
            Self::Assertion => (
                "weaker_assertion",
                format!("(and {common} v{x} ok{b} v{b} (or (not ok{a}) (not v{a})))"),
            ),
        }
    }

    fn matches(self, old: &Observation, new: &Observation) -> bool {
        match self {
            Self::Undefined => old.when.is_none() || new.when.is_none(),
            Self::Coverage => old.when == Some(true) && new.when == Some(false),
            Self::Assertion => {
                old.when == Some(true)
                    && new.when == Some(true)
                    && old.assertion != Some(true)
                    && new.assertion == Some(true)
            }
        }
    }
}

impl Pair {
    pub(super) fn confirm(
        &self,
        id: &str,
        q: Question,
        values: &[String],
    ) -> Result<Witness, String> {
        // INVARIANT: validate both sides independently before showing a lost
        // input. A translation or binding mismatch cannot be evidence of a change.
        let mut old = replay(&self.before.spec, &self.before.program, values)?;
        let mut new = replay(&self.after.spec, &self.after.program, values)?;
        let before = old.checks.remove(id).ok_or("missing prior observation")?;
        let after = new.checks.remove(id).ok_or("missing revised observation")?;
        if old.inputs != new.inputs || old.outputs != new.outputs || !q.matches(&before, &after) {
            return Err("solver assignment did not replay".into());
        }
        let inputs = self.before.spec.inputs[..self.input_count]
            .iter()
            .map(|field| (field.name.clone(), old.inputs[&field.name].clone()))
            .collect();
        Ok(Witness {
            inputs,
            outputs: old.outputs,
            before,
            after,
        })
    }

    pub(super) fn questions(
        &self,
        old_index: usize,
        new_index: usize,
    ) -> [(Question, &'static str, String); 3] {
        [Question::Undefined, Question::Coverage, Question::Assertion].map(|question| {
            let (purpose, expr) = question.predicate(
                self.before.program.goals[old_index],
                self.revised_goals[new_index],
            );
            (question, purpose, format!("(assert {expr})\n(check-sat)"))
        })
    }

    pub async fn checks(
        &self,
        id: &str,
        old_index: usize,
        new_index: usize,
        budget: Duration,
    ) -> Vec<ReviewCheck> {
        let mut checks = Vec::new();
        for (question, purpose, suffix) in self.questions(old_index, new_index) {
            let query = format!("{}{suffix}", self.prefix);
            let start = Instant::now();
            let answer = solver::solve(&query, self.order.len(), budget).await;
            let mut check = ReviewCheck {
                purpose,
                suffix,
                elapsed_ms: start.elapsed().as_millis(),
                status: "unresolved",
                assignment: None,
                witness: None,
                reason: None,
            };
            match answer {
                Answer::Error(reason) => {
                    check.status = "error";
                    check.reason = Some(reason);
                }
                Answer::Unknown(reason) => check.reason = Some(reason),
                Answer::Unsat => check.status = "unsat",
                Answer::Sat(values) => {
                    match self.confirm(id, question, &values) {
                        Err(e) => check.reason = Some(e),
                        Ok(witness) => {
                            check.witness = Some(witness);
                            if matches!(question, Question::Undefined) {
                                check.reason = Some("guard undefined on the shared domain".into());
                            } else {
                                check.status = "witness";
                            }
                        }
                    }
                    check.assignment = Some(values);
                }
            }
            checks.push(check);
        }
        checks
    }
}
