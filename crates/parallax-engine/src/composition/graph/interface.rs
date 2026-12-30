//! Expose only the validated caller wiring to source adapters.
use std::collections::BTreeMap;

use super::input::Graph;
use crate::ir::{Expr, Field, Type};

pub struct Signature {
    pub arguments: Vec<Type>,
    pub result: Type,
}

pub struct Site {
    pub contract: String,
    pub arguments: Vec<String>,
}

/// A single direct return from a validated graph. This projection cannot
/// establish a proof or replace validation of any implementation.
pub struct Wiring {
    pub inputs: Vec<Field>,
    pub result: Type,
    pub returned: String,
    pub contracts: BTreeMap<String, Signature>,
    pub calls: BTreeMap<String, Site>,
}

pub fn wiring(bytes: &[u8]) -> Result<Wiring, String> {
    let graph = Graph::parse(bytes)?;
    // A hidden calculation after the last call would make matching the call
    // list insufficient to establish even structural correspondence.
    let ([output], [binding]) = (graph.outputs.as_slice(), graph.bindings.as_slice()) else {
        return Err("expected one output and one direct return binding".into());
    };
    let Expr::Ref(returned) = &binding.value else {
        return Err("expected a direct reference to a call result".into());
    };
    if output.name != binding.name || !graph.calls.iter().any(|call| &call.name == returned) {
        return Err("expected the output to name a call result".into());
    }
    let mut contracts = BTreeMap::new();
    let mut calls = BTreeMap::new();
    for site in graph.calls {
        let contract = site.contract;
        contracts
            .entry(contract.id.clone())
            .or_insert_with(|| Signature {
                arguments: contract.inputs.iter().map(|f| f.ty).collect(),
                result: contract.result.ty,
            });
        calls.insert(
            site.name,
            Site {
                contract: contract.id,
                arguments: site.arguments,
            },
        );
    }
    Ok(Wiring {
        inputs: graph.inputs,
        result: output.ty,
        returned: returned.clone(),
        contracts,
        calls,
    })
}
