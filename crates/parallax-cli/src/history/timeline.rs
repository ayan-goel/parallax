//! Compare only adjacent, replayed revisions with the same specification and
//! verification settings. Never bridge a gap using an earlier passing result.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use parallax_engine::verify::evidence::Audit;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Deserialize, Serialize, PartialEq)]
struct Settings {
    version: u32,
    engine_version: String,
    solver_version: String,
    timeout_ms: u64,
    cache: Option<CacheMode>,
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

struct Baseline {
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

    pub fn record(&mut self, mut row: Value, report: &str, audit: Audit) -> Result<()> {
        row["audit"] = json!(audit);
        if audit.exit_code != 0 {
            self.gap(
                row,
                audit.exit_code,
                "snapshot did not pass evidence replay",
            );
            return Ok(());
        }
        let current: Checked = serde_json::from_str(report)?;
        let failures: BTreeSet<_> = current
            .results
            .iter()
            .filter(|c| c.required && c.approved && c.outcome == "refuted")
            .map(|c| c.id.clone())
            .collect();
        row["spec_sha256"] = json!(current.spec_sha256);
        row["model_sha256"] = json!(current.model_sha256);
        row["settings"] = json!(current.settings);
        row["claims"] = json!(current.results);
        row["failures"] = json!(failures);

        // Changing the query budget or isolation mode cannot change a
        // definitive verdict about exactly the same typed inputs.
        let identity = (current.spec_sha256.clone(), current.model_sha256);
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
                spec_sha256: current.spec_sha256,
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

    pub fn finish(self) -> Value {
        json!({
            "target":"model_history","version":1,"release_authority":false,
            "exit_code":self.exit,"first_failure":self.first_failure,"entries":self.entries
        })
    }
}

fn compare(before: &Baseline, after: &Baseline, row: &mut Value) -> &'static str {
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
