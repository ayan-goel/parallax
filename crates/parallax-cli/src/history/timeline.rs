//! Compare only adjacent, replayed revisions with the same specification and
//! verification settings. Never bridge a gap using an earlier passing result.

use std::collections::{BTreeMap, BTreeSet};

use super::storage::Inputs;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Deserialize, Serialize, PartialEq)]
struct Settings {
    version: u32,
    engine_version: String,
    solver_version: String,
    timeout_ms: u64,
    cache: Option<CacheMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<CompilerSettings>,
}

#[derive(Deserialize, Serialize, PartialEq)]
struct CompilerSettings {
    frontend_version: String,
    compiler: Compiler,
}

#[derive(Deserialize, Serialize, PartialEq)]
struct Compiler {
    version: String,
    flags: Vec<String>,
}

#[derive(Deserialize)]
struct SourceFile {
    sha256: String,
}

#[derive(Deserialize)]
struct SourceReport {
    base: SourceFile,
    candidate: SourceFile,
    frontend_version: String,
    compiler: Compiler,
    results: Vec<Claim>,
    decision: String,
    report: Checked,
}

#[derive(Deserialize, Serialize, PartialEq)]
struct CacheMode {
    forced_fresh: bool,
}

#[derive(Deserialize, Serialize, PartialEq)]
struct Claim {
    id: String,
    revision: u32,
    required: bool,
    approved: bool,
    outcome: String,
}

// A compact projection, used only after the engine validates the complete
// original report. No saved formulas or commands are interpreted here.
#[derive(Deserialize)]
struct Checked {
    spec_sha256: String,
    model_sha256: String,
    decision: String,
    #[serde(flatten)]
    settings: Settings,
    results: Vec<Claim>,
}

#[derive(Deserialize)]
struct StateReport {
    original_spec_sha256: String,
    system_sha256: String,
    report: Checked,
}

struct Baseline {
    system_sha256: Option<String>,
    base_sha256: Option<String>,
    spec_sha256: String,
    settings: Settings,
    failures: BTreeSet<String>,
}

#[derive(Default)]
pub(super) struct Timeline {
    entries: Vec<Value>,
    first_failure: Option<Value>,
    previous: Option<Baseline>,
    seen: BTreeMap<(String, String), Vec<Claim>>,
    exit: u8,
}

impl Timeline {
    pub fn gap(&mut self, mut row: Value, code: u8, reason: &str) {
        row["change"] = json!("gap");
        row["diagnostic"] = json!(reason);
        self.exit = self.exit.max(code);
        self.previous = None;
        self.entries.push(row);
    }

    pub fn record(&mut self, mut row: Value, report: &str, inputs: &Inputs) -> Result<()> {
        let mut base_sha256 = None;
        let mut system_sha256 = None;
        let mut original_spec = None;
        let current: Checked = match inputs {
            Inputs::Model { .. } => serde_json::from_str(report)?,
            Inputs::State { .. } => {
                let state: StateReport = serde_json::from_str(report)?;
                // Compare exact documents across revisions. The expanded digest
                // still identifies the actual queries for contradiction detection.
                row["expanded_spec_sha256"] = json!(state.report.spec_sha256);
                row["system_sha256"] = json!(state.system_sha256);
                system_sha256 = Some(state.system_sha256);
                original_spec = Some(state.original_spec_sha256);
                state.report
            }
            Inputs::Source { .. } => {
                // Project source outcomes only after checking the entire wrapper.
                // Harness hashes can vary with witnesses, so they are not settings.
                let pair: SourceReport = serde_json::from_str(report)?;
                row["base_sha256"] = json!(pair.base.sha256);
                row["candidate_sha256"] = json!(pair.candidate.sha256);
                let mut checked = pair.report;
                checked.settings.source = Some(CompilerSettings {
                    frontend_version: pair.frontend_version,
                    compiler: pair.compiler,
                });
                checked.results = pair.results;
                checked.decision = pair.decision;
                base_sha256 = Some(pair.base.sha256);
                checked
            }
        };
        let failures: BTreeSet<_> = current
            .results
            .iter()
            .filter(|c| c.required && c.approved && c.outcome == "refuted")
            .map(|c| c.id.clone())
            .collect();
        let spec_sha256 = original_spec.unwrap_or_else(|| current.spec_sha256.clone());
        row["spec_sha256"] = json!(spec_sha256);
        row["model_sha256"] = json!(current.model_sha256);
        row["settings"] = json!(current.settings);
        row["claims"] = json!(current.results);
        row["failures"] = json!(failures);

        // Changing the query budget or isolation mode cannot change a
        // definitive verdict about exactly the same typed inputs.
        let identity = (current.spec_sha256, current.model_sha256);
        if self
            .seen
            .get(&identity)
            .is_some_and(|prior| prior != &current.results)
        {
            self.gap(row, 3, "contradictory outcomes for identical inputs");
            return Ok(());
        }
        self.seen.insert(identity, current.results);
        if !failures.is_empty() && self.first_failure.is_none() {
            self.first_failure = Some(json!({"revision":row["revision"],"ids":failures}));
        }
        if current.decision == "incomplete" {
            row["change"] = json!("incomplete");
            self.exit = self.exit.max(2);
            self.previous = None;
        } else {
            let now = Baseline {
                base_sha256,
                spec_sha256,
                system_sha256,
                settings: current.settings,
                failures,
            };
            let change = match self.previous.as_ref() {
                None if self.entries.is_empty() => "baseline",
                None => "after_gap",
                Some(prior) => compare(prior, &now, &mut row),
            };
            row["change"] = json!(change);
            self.previous = Some(now);
        }
        self.entries.push(row);
        Ok(())
    }

    pub fn finish(self, target: &str) -> Value {
        json!({
            "target":target,"version":1,"release_authority":false,
            "exit_code":self.exit,"first_failure":self.first_failure,"entries":self.entries
        })
    }
}

fn compare(before: &Baseline, after: &Baseline, row: &mut Value) -> &'static str {
    if before.base_sha256.is_some() != after.base_sha256.is_some()
        || before.system_sha256.is_some() != after.system_sha256.is_some()
    {
        return "target_changed";
    }
    if before.system_sha256 != after.system_sha256 {
        return "system_changed";
    }
    if before.base_sha256 != after.base_sha256 {
        return "baseline_changed";
    }
    match (
        before.spec_sha256 != after.spec_sha256,
        before.settings != after.settings,
    ) {
        (true, true) => return "requirements_and_settings_changed",
        (true, false) => return "requirements_changed",
        (false, true) => return "settings_changed",
        _ => (),
    }
    let new: Vec<_> = after.failures.difference(&before.failures).collect();
    let resolved: Vec<_> = before.failures.difference(&after.failures).collect();
    row["new_failures"] = json!(new);
    row["resolved"] = json!(resolved);
    match (new.is_empty(), resolved.is_empty()) {
        (true, true) => "unchanged",
        (true, false) => "fix",
        (false, true) => "regression",
        (false, false) => "mixed",
    }
}
