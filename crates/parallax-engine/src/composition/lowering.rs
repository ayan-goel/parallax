//! Generate ordinary model-v1 verification problems for the three obligations.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::ir::{Binding, Expr, Field, Requirement};

const POST: &str = "__parallax_postcondition";

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Contract {
    pub(super) version: u32,
    pub(super) id: String,
    pub(super) revision: u32,
    pub(super) scope: String,
    pub(super) approved: bool,
    pub(super) inputs: Vec<Field>,
    pub(super) result: Field,
    pub(super) requires: Expr,
    pub(super) ensures: Expr,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Caller {
    version: u32,
    scope: String,
    inputs: Vec<Field>,
    arguments: Vec<Binding>,
    outputs: Vec<Field>,
    bindings: Vec<Binding>,
    pub(super) requirements: Vec<Requirement>,
}

pub(super) fn validate(contract: &Contract, caller: &Caller) -> Result<(), String> {
    if contract.version != 1 || caller.version != 1 {
        return Err("only contract and caller version 1 are supported".into());
    }
    if contract.inputs.is_empty()
        || contract.inputs.len() != caller.arguments.len()
        || !contract
            .inputs
            .iter()
            .zip(&caller.arguments)
            .all(|(f, b)| f.name == b.name)
    {
        return Err("supply each formal argument once in declaration order".into());
    }
    // The caller never binds the result itself. Reject collisions rather than
    // letting an actual input or helper stand in for the implementation's return.
    let mut hidden = BTreeSet::from([POST]);
    for field in contract.inputs.iter().chain([&contract.result]) {
        if !hidden.insert(&field.name) {
            return Err(format!(
                "duplicate or reserved contract name '{}'",
                field.name
            ));
        }
    }
    for name in caller
        .inputs
        .iter()
        .chain(&caller.outputs)
        .map(|f| &f.name)
        .chain(caller.bindings.iter().map(|b| &b.name))
    {
        if hidden.contains(name.as_str()) {
            return Err(format!("caller name '{name}' conflicts with contract"));
        }
    }
    // A reviewer approves claims about the caller interface. Access to a
    // generated argument or abstract result could weaken their guard silently.
    for req in &caller.requirements {
        if uses_hidden(&req.when, &hidden) || uses_hidden(&req.assert, &hidden) {
            return Err(format!(
                "{}: caller claim references an internal name",
                req.id
            ));
        }
    }
    Ok(())
}

pub(super) fn uses_hidden(expr: &Expr, names: &BTreeSet<&str>) -> bool {
    use Expr::*;
    match expr {
        Ref(name) => names.contains(name.as_str()),
        U64(_) | Bool(_) => false,
        Wide(a) | Narrow(a) | Defined(a) | Not(a) | Mul(a, _) | Div(a, _) => uses_hidden(a, names),
        And(a, b) | Or(a, b) | Eq(a, b) | Lt(a, b) | Le(a, b) | Add(a, b) | Sub(a, b) => {
            uses_hidden(a, names) || uses_hidden(b, names)
        }
        If(c, a, b) => uses_hidden(c, names) || uses_hidden(a, names) || uses_hidden(b, names),
    }
}

fn bytes(value: Value) -> Result<Vec<u8>, String> {
    serde_json::to_vec(&value).map_err(|e| e.to_string())
}

pub(super) fn implementation(c: &Contract) -> Result<Vec<u8>, String> {
    // A postcondition can ignore its result. Independently insist that the
    // implementation returns a defined value throughout the admitted region.
    bytes(json!({
        "version":1, "scope":c.scope, "inputs":c.inputs, "outputs":[c.result],
        "requirements":[{
            "id":c.id, "revision":c.revision, "approved":c.approved, "required":true,
            "description":"Every admitted call returns a defined result satisfying the contract.",
            "when":c.requires, "assert":{"and":[{"defined":{"ref":c.result.name}},c.ensures]}
        }]
    }))
}

fn defined(fields: &[Field]) -> Value {
    // Balance the conjunction to keep JSON nesting logarithmic in arity.
    if fields.len() == 1 {
        return json!({"defined":{"ref":fields[0].name}});
    }
    let (left, right) = fields.split_at(fields.len() / 2);
    json!({"and":[defined(left),defined(right)]})
}

pub(super) fn precondition(c: &Contract, caller: &Caller) -> Result<(Vec<u8>, Vec<u8>), String> {
    // The call is unconditional. The result is absent here, so no actual
    // argument can depend on this call or accidentally create a cycle.
    let spec = bytes(json!({
        "version":1,"scope":caller.scope,"inputs":caller.inputs,"outputs":c.inputs,
        "requirements":[{
            "id":c.id, "revision":c.revision, "approved":c.approved,"required":true,
            "description":"Actual arguments are defined and satisfy the precondition on every call.",
            "assert":{"and":[defined(&c.inputs),c.requires]}
        }]
    }))?;
    let model = bytes(json!({"version":1,"bindings":caller.arguments}))?;
    Ok((spec, model))
}

pub(super) fn downstream(
    c: &Contract,
    caller: &Caller,
    contract_sha256: &str,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    // Universal quantification over a fresh input covers *every* return allowed
    // by the contract. Only the actuals and the contract predicate constrain it.
    let inputs: Vec<_> = caller.inputs.iter().chain([&c.result]).collect();
    let mut definitions: Vec<_> = caller.arguments.iter().map(|b| json!(b)).collect();
    definitions.push(json!({"name":POST,"value":c.ensures}));
    let requirements: Vec<_> = caller
        .requirements
        .iter()
        .map(|req| {
            let mut value = json!(req);
            value["when"] = json!({"and":[{"ref":POST},req.when]});
            value
        })
        .collect();
    // Bind the original contract bytes even when a revision or assumption
    // changes without altering the SMT. Caller proof reuse must respect both.
    let scope = format!(
        "{}\nSingle-call contract {} r{} SHA-256 {}",
        caller.scope, c.id, c.revision, contract_sha256
    );
    let spec = bytes(json!({
        "version":1,"scope":scope,"inputs":inputs,"outputs":caller.outputs,
        "definitions":definitions,"requirements":requirements
    }))?;
    let bindings: Vec<_> = caller.arguments.iter().chain(&caller.bindings).collect();
    let model = bytes(json!({"version":1,"bindings":bindings}))?;
    Ok((spec, model))
}

/// Inline only after the callee, arguments and original downstream model have
/// all type-checked independently. Otherwise an unresolved name could bind to
/// another component's helper, changing what the contract was meant to prove.
pub(super) fn concrete(
    caller: &Caller,
    implementation: &[u8],
) -> Result<(Vec<u8>, Vec<u8>), String> {
    let implementation: crate::ir::Model =
        serde_json::from_slice(implementation).map_err(|e| e.to_string())?;
    let bindings: Vec<_> = caller
        .arguments
        .iter()
        .chain(&implementation.bindings)
        .chain(&caller.bindings)
        .collect();
    let spec = bytes(
        json!({"version":1,"inputs":caller.inputs,"outputs":caller.outputs,
        "scope":caller.scope,"requirements":caller.requirements}),
    )?;
    // Duplicate private names fail normal compilation. Never resolve a collision
    // by silently picking one component's binding.
    Ok((spec, bytes(json!({"version":1,"bindings":bindings}))?))
}
