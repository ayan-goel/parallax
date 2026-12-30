//! Resolve an explicit set of typed modules without loading paths from a document.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{
    digest, encode,
    input::{Contract, Graph},
};
use crate::ir::{Binding, Field, Model, Requirement};

const LIMIT: usize = 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Module {
    version: u32,
    contract: Contract,
    implementation: Model,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Wiring<C> {
    version: u32,
    scope: String,
    inputs: Vec<Field>,
    calls: Vec<C>,
    outputs: Vec<Field>,
    bindings: Vec<Binding>,
    requirements: Vec<Requirement>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Site {
    name: String,
    arguments: Vec<String>,
    id: String,
    revision: u32,
    contract_sha256: String,
}

#[derive(Serialize)]
struct Resolved<'a> {
    name: String,
    arguments: Vec<String>,
    contract: &'a Contract,
    implementation: &'a Model,
}

/// Exact contract identity for a v1 wiring reference. The implementation is
/// intentionally excluded so a changed body can be checked under the same policy.
#[derive(Serialize)]
pub struct Identity {
    id: String,
    revision: u32,
    contract_sha256: String,
}

fn module(bytes: &[u8]) -> Result<Module, String> {
    if bytes.len() > LIMIT {
        return Err("module exceeds 1 MiB".into());
    }
    let m: Module = serde_json::from_slice(bytes).map_err(|e| format!("invalid module: {e}"))?;
    if m.version != 1 || m.contract.version != 1 || m.implementation.version != 1 {
        return Err("expected module, contract and implementation v1".into());
    }
    Ok(m)
}

/// Extract the same typed contract hash as the graph checker. Assembly checks
/// semantics of names and wiring separately. This diagnostic grants no approval.
pub fn identity(bytes: &[u8]) -> Result<Identity, String> {
    let contract = module(bytes)?.contract;
    Ok(Identity {
        contract_sha256: digest(&encode(&contract)?),
        id: contract.id,
        revision: contract.revision,
    })
}

/// Build a dependency-ordered, compact v1 graph. Reject every unused input
/// because it could be the intended replacement for another module.
pub fn assemble(wiring: &[u8], modules: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    if wiring.len() > LIMIT || !(1..=16).contains(&modules.len()) {
        return Err("expected wiring up to 1 MiB and 1 to 16 modules".into());
    }
    let wiring: Wiring<Site> =
        serde_json::from_slice(wiring).map_err(|e| format!("invalid wiring: {e}"))?;
    if wiring.version != 1 || !(1..=16).contains(&wiring.calls.len()) {
        return Err("wiring v1 expects 1 to 16 calls".into());
    }
    let mut definitions = BTreeMap::new();
    for (i, bytes) in modules.iter().enumerate() {
        let m = module(bytes).map_err(|e| format!("module {}: {e}", i + 1))?;
        let id = m.contract.id.clone();
        let hash = digest(&encode(&m.contract)?);
        if definitions.insert(id.clone(), (m, hash)).is_some() {
            return Err(format!("duplicate module for contract '{id}'"));
        }
    }
    let mut used = BTreeSet::new();
    let mut calls = Vec::new();
    for site in wiring.calls {
        let (m, hash) = definitions
            .get(&site.id)
            .ok_or_else(|| format!("{}: missing module for '{}'", site.name, site.id))?;
        if site.revision != m.contract.revision || site.contract_sha256 != *hash {
            return Err(format!(
                "{}: contract revision or digest mismatch for '{}'",
                site.name, site.id
            ));
        }
        used.insert(site.id);
        calls.push(Resolved {
            name: site.name,
            arguments: site.arguments,
            contract: &m.contract,
            implementation: &m.implementation,
        });
    }
    if let Some(id) = definitions.keys().find(|id| !used.contains(*id)) {
        return Err(format!("unused module for contract '{id}'"));
    }
    let expanded = encode(&Wiring {
        version: wiring.version,
        scope: wiring.scope,
        inputs: wiring.inputs,
        calls,
        outputs: wiring.outputs,
        bindings: wiring.bindings,
        requirements: wiring.requirements,
    })?;
    // Use the normal graph validator and its canonical topological order. This
    // also caps repeated references after expanding shared implementations.
    let result = encode(&Graph::parse(&expanded)?)?;
    if result.len() > LIMIT {
        return Err("assembled graph exceeds 1 MiB".into());
    }
    Ok(result)
}
