//! Check call boundaries in isolation before lowering any shared assumptions.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::super::lowering;
use crate::{
    compile::compile,
    ir::{Binding, Field, Model, Requirement, Specification},
};

pub(super) use lowering::Contract;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Graph {
    pub(super) version: u32,
    pub(super) scope: String,
    pub(super) inputs: Vec<Field>,
    pub(super) calls: Vec<Call>,
    pub(super) outputs: Vec<Field>,
    pub(super) bindings: Vec<Binding>,
    pub(super) requirements: Vec<Requirement>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Call {
    pub(super) name: String,
    pub(super) contract: Contract,
    pub(super) implementation: Model,
    pub(super) arguments: Vec<String>,
}

impl Contract {
    pub(super) fn spec(&self) -> Result<Vec<u8>, String> {
        lowering::implementation(self)
    }
}

fn user_name(name: &str) -> Result<(), String> {
    // Ordinary identifier syntax and duplicates are checked by the model compiler.
    if name.starts_with("__pg_") {
        return Err(format!("reserved graph name '{name}'"));
    }
    Ok(())
}

impl Call {
    fn validate(&self) -> Result<(), String> {
        let c = &self.contract;
        if c.version != 1 || c.inputs.is_empty() {
            return Err("expected a v1 contract with at least one input".into());
        }
        if self.arguments.len() != c.inputs.len() {
            return Err(format!(
                "expected {} arguments, found {}",
                c.inputs.len(),
                self.arguments.len()
            ));
        }
        user_name(&self.name)?;
        user_name(&c.id)?;
        for field in c.inputs.iter().chain([&c.result]) {
            user_name(&field.name)?;
        }
        for binding in &self.implementation.bindings {
            user_name(&binding.name)?;
        }
        // No graph input, sibling call or caller helper can stand in for a
        // missing formal, implementation binding or contract result.
        let spec = serde_json::from_slice(&c.spec()?).map_err(|e| e.to_string())?;
        compile(&spec, &self.implementation)?;
        Ok(())
    }
}

impl Graph {
    pub(super) fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > 1024 * 1024 {
            return Err("graph exceeds 1 MiB".into());
        }
        let mut graph: Self =
            serde_json::from_slice(bytes).map_err(|e| format!("invalid graph: {e}"))?;
        if graph.version != 1 || !(1..=16).contains(&graph.calls.len()) {
            return Err("graph v1 expects 1 to 16 calls".into());
        }
        if graph.inputs.is_empty() || graph.requirements.is_empty() {
            return Err("declare caller inputs and requirements".into());
        }
        graph.validate_calls()?;
        graph.validate_caller()?;
        graph.order_calls()?;
        Ok(graph)
    }

    fn validate_calls(&self) -> Result<(), String> {
        let mut types = BTreeMap::new();
        for input in &self.inputs {
            types.insert(&input.name, input.ty);
        }
        let mut contracts = BTreeMap::new();
        for call in &self.calls {
            if types.insert(&call.name, call.contract.result.ty).is_some() {
                return Err(format!("duplicate or shadowed call name '{}'", call.name));
            }
            call.validate().map_err(|e| format!("{}: {e}", call.name))?;
            // Several sites may invoke the same helper. One identity cannot
            // stand for two contracts or two different bodies within a run.
            let id = &call.contract.id;
            let identity = serde_json::to_vec(&(&call.contract, &call.implementation))
                .map_err(|e| e.to_string())?;
            if contracts.get(id).is_some_and(|other| other != &identity) {
                return Err(format!("inconsistent definitions for contract '{id}'"));
            }
            contracts.insert(id, identity);
        }
        for call in &self.calls {
            for (arg, formal) in call.arguments.iter().zip(&call.contract.inputs) {
                let ty = types
                    .get(arg)
                    .ok_or_else(|| format!("{}: unknown argument '{arg}'", call.name))?;
                if *ty != formal.ty {
                    return Err(format!(
                        "{}: argument '{arg}' for '{}' expected {:?}, found {ty:?}",
                        call.name, formal.name, formal.ty
                    ));
                }
            }
        }
        Ok(())
    }

    fn validate_caller(&self) -> Result<(), String> {
        for field in self.inputs.iter().chain(&self.outputs) {
            user_name(&field.name)?;
        }
        for binding in &self.bindings {
            user_name(&binding.name)?;
        }
        // A call result acts as an input to the model only. Keep it out of
        // both parts of a claim even though the type checker sees an input.
        let hidden = self.calls.iter().map(|c| c.name.as_str()).collect();
        for req in &self.requirements {
            user_name(&req.id)?;
            if lowering::uses_hidden(&req.when, &hidden)
                || lowering::uses_hidden(&req.assert, &hidden)
            {
                return Err(format!("{}: caller claim references a call result", req.id));
            }
        }
        let mut spec: Specification = serde_json::from_value(json!({
            "version": self.version, "scope": self.scope,
            "inputs": self.inputs, "outputs": self.outputs,
            "requirements": self.requirements
        }))
        .map_err(|e| e.to_string())?;
        spec.inputs.extend(self.calls.iter().map(|c| Field {
            name: c.name.clone(),
            ty: c.contract.result.ty,
        }));
        let model = serde_json::from_value(json!({"version":1, "bindings":self.bindings}))
            .map_err(|e| e.to_string())?;
        compile(&spec, &model).map_err(|e| format!("caller: {e}"))?;
        Ok(())
    }

    fn order_calls(&mut self) -> Result<(), String> {
        // At most 16 sites. Choosing the first ready name each round keeps
        // ordering independent of both declaration order and argument order.
        let mut pending: BTreeMap<_, _> =
            self.calls.drain(..).map(|c| (c.name.clone(), c)).collect();
        while !pending.is_empty() {
            let ready = pending
                .values()
                .find(|c| c.arguments.iter().all(|arg| !pending.contains_key(arg)))
                .ok_or_else(|| "unsupported cycle in call graph".to_owned())?;
            let name = ready.name.clone();
            self.calls.push(pending.remove(&name).unwrap());
        }
        Ok(())
    }

    /// Walk direct edges once per ancestor, retaining shared dependencies once.
    pub(super) fn dependencies(&self, call: &Call) -> Vec<String> {
        let mut names = BTreeSet::new();
        let mut pending: Vec<_> = call.arguments.iter().collect();
        while let Some(arg) = pending.pop() {
            if let Some(parent) = self.calls.iter().find(|c| c.name == *arg) {
                if names.insert(&parent.name) {
                    pending.extend(&parent.arguments);
                }
            }
        }
        names.into_iter().cloned().collect()
    }
}
