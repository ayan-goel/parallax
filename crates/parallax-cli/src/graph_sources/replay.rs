//! Audit nested records independently, with all execution inputs supplied by
//! the current invocation. The recorded source inventory never selects files.
use super::{combined_exit, contradictions, Inputs};
use parallax_engine::{
    composition::graph::evidence as graph, policy::Outcome, verify::evidence::parse_document,
};
use parallax_rust::helper::evidence as helper;
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Serialize)]
pub(super) struct Audit {
    target: &'static str,
    version: u32,
    release_authority: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    git: Option<Value>,
    report_sha256: String,
    saved_exit_code: Option<u8>,
    pub(super) exit_code: u8,
    graph_audit: Option<graph::Audit>,
    helper_audits: BTreeMap<String, helper::Audit>,
    diagnostic: Option<String>,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(super) async fn audit(bytes: &[u8], inputs: &Inputs, caller: &Value, timeout: u64) -> Audit {
    let mut audit = Audit {
        target: "rust_graph_sources_replay",
        version: if inputs.git.is_some() { 2 } else { 1 },
        git: inputs.git.clone(),
        release_authority: false,
        report_sha256: digest(bytes),
        saved_exit_code: None,
        exit_code: 2,
        graph_audit: None,
        helper_audits: BTreeMap::new(),
        diagnostic: None,
    };
    match audit.run(bytes, inputs, caller, timeout).await {
        Ok(()) => audit.exit_code = 0,
        Err(reason) => audit.diagnostic = Some(reason),
    }
    audit
}

fn exit_code(value: &Value) -> Result<u8, String> {
    match value["exit_code"].as_u64() {
        Some(code @ 0..=2) => Ok(code as u8),
        _ => Err("expected a completed check".into()),
    }
}

fn original_claim(value: &Value) -> Result<(&str, Outcome), String> {
    let first = &value["results"][0];
    let id = first["id"].as_str().ok_or("missing contract ID")?;
    let outcome = match first["outcome"].as_str() {
        Some("proven") => Outcome::Proven,
        Some("refuted") => Outcome::Refuted,
        _ => return Err("inconclusive implementation claim".into()),
    };
    Ok((id, outcome))
}

struct Records {
    graph: Value,
    helpers: BTreeMap<String, Value>,
    code: u8,
}

fn validate(
    bytes: &[u8],
    inputs: &Inputs,
    caller: &Value,
    timeout: u64,
) -> Result<Records, String> {
    let mut saved = parse_document(bytes)?;
    let model = saved.get_mut("graph").ok_or("missing graph")?.take();
    let mut entries = saved
        .get_mut("helpers")
        .and_then(Value::as_object_mut)
        .map(std::mem::take)
        .ok_or("missing helpers")?;
    let sources = &inputs.sources;
    let hash = digest(&inputs.graph);
    if model["graph_sha256"] != hash || entries.len() != sources.len() {
        return Err("graph or helper inventory differs".into());
    }
    // A normal graph audit also accepts cached caller proofs. This command
    // only produces fresh checks, so substituted cached stages are invalid.
    for key in ["abstract_caller", "concrete_caller"] {
        if !model[key].is_null() && model[key]["version"] != 1 {
            return Err("expected a fresh caller check".into());
        }
    }
    let mut helpers = BTreeMap::new();
    let mut codes = Vec::new();
    for (id, (sites, source)) in sources {
        let mut entry = entries.remove(id).ok_or("missing helper entry")?;
        let check = entry
            .get_mut("check")
            .ok_or("missing helper report")?
            .take();
        if entry != json!({"sites":sites,"check":null})
            || check["site"] != sites[0]
            || check["contract"] != *id
            || check["graph_sha256"] != hash
            || check["source_sha256"] != digest(source)
        {
            return Err(format!("site coverage or identity differs for {id}"));
        }
        codes.push(exit_code(&check)?);
        helpers.insert(id.clone(), check);
    }
    let calls = model["calls"].as_array().ok_or("missing graph calls")?;
    let claims = calls
        .iter()
        .map(|c| &c["callee"])
        .chain(helpers.values().map(|h| &h["report"]))
        .map(original_claim)
        .collect::<Result<Vec<_>, _>>()?;
    if !contradictions(claims.into_iter()).is_empty() {
        return Err("conflicting saved implementation claims".into());
    }
    let code = combined_exit(
        exit_code(&model)?,
        caller["matches"] == true,
        false,
        codes.into_iter(),
    );
    // Compare the entire remaining envelope. Each removed record must also
    // pass its dedicated auditor before this reconstructed exit is trusted.
    let mut expected = json!({"version":1,"target":"rust_graph_sources","release_authority":false,
        "caller_executed":false,"timeout_ms":timeout,"caller":caller,"graph":null,
        "helpers":{},"conflicts":[],"exit_code":code});
    // Keep the Git identities mandatory even for equal bytes at a new path.
    if let Some(git) = &inputs.git {
        expected["version"] = 2.into();
        expected["git"] = git.clone();
    }
    if saved != expected {
        return Err("changed caller, budget, summary or diagnostic fields".into());
    }
    Ok(Records {
        graph: model,
        helpers,
        code,
    })
}

impl Audit {
    async fn run(
        &mut self,
        bytes: &[u8],
        inputs: &Inputs,
        caller: &Value,
        timeout: u64,
    ) -> Result<(), String> {
        let records = validate(bytes, inputs, caller, timeout)?;
        let nested = serde_json::to_vec(&records.graph).map_err(|e| e.to_string())?;
        let result = graph::audit(&nested, &inputs.graph, timeout, true).await;
        let code = result.exit_code;
        self.graph_audit = Some(result);
        if code != 0 {
            self.exit_code = code;
            return Err("graph replay failed".into());
        }
        for (id, (sites, source)) in &inputs.sources {
            let nested = serde_json::to_vec(&records.helpers[id]).map_err(|e| e.to_string())?;
            let result = helper::audit(&nested, &inputs.graph, &sites[0], source, timeout).await;
            let code = result.exit_code;
            self.helper_audits.insert(id.clone(), result);
            if code != 0 {
                self.exit_code = code;
                return Err(format!("helper replay failed for {id}"));
            }
        }
        self.saved_exit_code = Some(records.code);
        Ok(())
    }
}
