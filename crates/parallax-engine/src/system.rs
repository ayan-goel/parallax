//! Generate the two state invariant obligations from one reviewed expression.

pub mod evidence;
pub mod review;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{
    ir::{Expr, Requirement, Specification},
    verify::{verify, verify_state_cached, CacheOptions, Report},
};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct System {
    pub version: u32,
    pub revision: u32,
    pub approved: bool,
    pub state: Vec<String>,
    pub events: Vec<String>,
    pub invariant: Expr,
}

#[derive(Debug, Serialize)]
pub struct Induction {
    pub version: u32,
    pub target: &'static str,
    pub exit_code: u8,
    pub system_sha256: String,
    pub original_spec_sha256: String,
    pub system: System,
    pub report: Report,
}

impl System {
    pub(crate) fn validate(&self, spec: &Specification) -> Result<(), String> {
        if self.version != 1
            || self.revision == 0
            || self.state.is_empty()
            || self.events.is_empty()
        {
            return Err(
                "system v1 needs a positive revision, state fields and event fields".into(),
            );
        }
        let mut used = BTreeSet::new();
        for key in self.state.iter().chain(&self.events) {
            if !used.insert(key) || !spec.inputs.iter().any(|input| &input.name == key) {
                return Err(format!("unknown or repeated system input '{key}'"));
            }
        }
        // Every successor must be legal as the next state's input. Otherwise
        // a single step could leave the domain assumed by the induction proof.
        for name in &self.state {
            let ty = spec.inputs.iter().find(|f| &f.name == name).unwrap().ty;
            for prefix in ["initial", "next"] {
                let key = format!("{prefix}_{name}");
                if !spec.outputs.iter().any(|f| f.name == key && f.ty == ty) {
                    return Err(format!("expected {ty:?} output '{key}'"));
                }
            }
        }
        self.assertion(spec, "next")?;
        Ok(())
    }

    fn assertion(&self, spec: &Specification, prefix: &str) -> Result<Value, String> {
        // Work on the serialized typed expression. Restrict free variables to
        // state and fixed inputs so no helper can capture a different event.
        let mut expr = json!(self.invariant);
        let mut stack = vec![&mut expr];
        while let Some(node) = stack.pop() {
            match node {
                Value::Object(map) if map.contains_key("ref") => {
                    let name = map["ref"].as_str().expect("typed reference");
                    if self.events.iter().any(|n| n == name)
                        || !spec.inputs.iter().any(|f| f.name == name)
                    {
                        return Err(format!(
                            "invariant references '{name}' outside state and constants"
                        ));
                    }
                    if self.state.iter().any(|n| n == name) {
                        let target = format!("{prefix}_{name}");
                        map.insert("ref".into(), Value::String(target));
                    }
                }
                Value::Object(map) => stack.extend(map.values_mut()),
                Value::Array(values) => stack.extend(values),
                _ => {}
            }
        }
        // Even fields omitted by the invariant must be defined for the next event.
        let mut terms: Vec<_> = self
            .state
            .iter()
            .map(|n| json!({"defined":{"ref":format!("{prefix}_{n}")}}))
            .collect();
        terms.push(expr);
        Ok(all(&terms))
    }

    fn obligation(&self, spec: &Specification, base: bool) -> Result<Requirement, String> {
        let (id, prefix, description) = if base {
            (
                "IND-BASE",
                "initial",
                "Reset establishes the state invariant for every input.",
            )
        } else {
            (
                "IND-STEP",
                "next",
                "Every event preserves the invariant on admitted states.",
            )
        };
        let guard = if base {
            json!({"bool":true})
        } else {
            json!(self.invariant)
        };
        serde_json::from_value(json!({
            "id":id,"revision":self.revision,"approved":self.approved,"required":true,
            "description":description,"when":guard,"assert":self.assertion(spec,prefix)?
        }))
        .map_err(|e| e.to_string())
    }
}

fn all(terms: &[Value]) -> Value {
    if let [term] = terms {
        return term.clone();
    }
    let (left, right) = terms.split_at(terms.len() / 2);
    json!({"and":[all(left),all(right)]})
}

/// Check the original manifest and two generated proof obligations. A rejected
/// step is a witness against induction, not evidence of a reachable trace.
pub async fn induct(
    spec_bytes: &[u8],
    model: &[u8],
    system_bytes: &[u8],
    timeout_ms: u64,
) -> Result<Induction, String> {
    run(spec_bytes, model, system_bytes, timeout_ms, None).await
}

/// Opt in to isolated v2 queries with a caller-trusted local proof store.
/// The full state definition is part of every key, even for business rules.
pub async fn induct_cached(
    spec: &[u8],
    model: &[u8],
    system: &[u8],
    timeout_ms: u64,
    options: CacheOptions<'_>,
) -> Result<Induction, String> {
    // Direct library users share the input ceiling enforced on replay.
    if [spec, model, system].iter().any(|b| b.len() > 1024 * 1024) {
        return Err("cached induction input exceeds 1 MiB".into());
    }
    run(spec, model, system, timeout_ms, Some(options)).await
}

async fn run(
    spec_bytes: &[u8],
    model: &[u8],
    system_bytes: &[u8],
    timeout_ms: u64,
    options: Option<CacheOptions<'_>>,
) -> Result<Induction, String> {
    let (system, bytes) = expand(spec_bytes, system_bytes)?;
    let system_sha256 = format!("{:x}", Sha256::digest(system_bytes));
    let report = match options {
        Some(options) => {
            // Cached attempts must stay within the replayable input domain.
            if bytes.len() > 1024 * 1024 {
                return Err("expanded state manifest exceeds 1 MiB".into());
            }
            verify_state_cached(&bytes, model, timeout_ms, options, &system_sha256).await?
        }
        None => verify(&bytes, model, timeout_ms).await?,
    };
    Ok(Induction {
        version: report.version,
        target: "state_invariant",
        exit_code: report.exit_code,
        system_sha256,
        original_spec_sha256: format!("{:x}", Sha256::digest(spec_bytes)),
        system,
        report,
    })
}

/// Generate the full manifest used by induction, including both invariant
/// obligations. Strategy checks must freeze this before evaluating an edit.
pub fn obligations(spec_bytes: &[u8], system_bytes: &[u8]) -> Result<Vec<u8>, String> {
    expand(spec_bytes, system_bytes).map(|(_, bytes)| bytes)
}

// Keep generation and replay on the same typed substitution path.
fn expand(spec_bytes: &[u8], system_bytes: &[u8]) -> Result<(System, Vec<u8>), String> {
    let mut spec: Specification = serde_json::from_slice(spec_bytes).map_err(|e| e.to_string())?;
    let system: System = serde_json::from_slice(system_bytes).map_err(|e| e.to_string())?;
    system.validate(&spec)?;
    if !spec.requirements.iter().any(|r| r.required) {
        return Err("the original manifest must have a required claim".into());
    }
    for base in [true, false] {
        let req = system.obligation(&spec, base)?;
        if spec.requirements.iter().any(|r| r.id == req.id) {
            return Err(format!("reserved induction ID '{}'", req.id));
        }
        spec.requirements.push(req);
    }
    let bytes = serde_json::to_vec(&spec).map_err(|e| e.to_string())?;
    Ok((system, bytes))
}
