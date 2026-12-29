//! Build ordinary model problems with a private namespace for each inlined call.
use std::collections::BTreeMap;

use serde_json::{json, Value};

use super::input::{Call, Graph};
use crate::ir::Expr;

type Names = BTreeMap<String, String>;
type Problem = Result<(Vec<u8>, Vec<u8>), String>;

// Rewrite only typed references. A missing translation must never silently
// capture a name from the enclosing caller or a neighboring implementation.
fn rename(expr: &Expr, names: &Names) -> Result<Value, String> {
    let mut value = json!(expr);
    let mut pending = vec![&mut value];
    while let Some(node) = pending.pop() {
        match node {
            Value::Object(map) if map.contains_key("ref") => {
                let key = map["ref"].as_str().expect("typed reference");
                let name = names
                    .get(key)
                    .ok_or_else(|| format!("unknown local '{key}'"))?;
                map.insert("ref".into(), json!(name));
            }
            Value::Object(map) => pending.extend(map.values_mut()),
            Value::Array(list) => pending.extend(list),
            _ => {}
        }
    }
    Ok(value)
}

fn actuals(call: &Call) -> Names {
    call.contract
        .inputs
        .iter()
        .zip(&call.arguments)
        .map(|(field, name)| (field.name.clone(), name.clone()))
        .collect()
}

fn inline(graph: &Graph, only: Option<&[String]>) -> Result<Vec<Value>, String> {
    let mut bindings = Vec::new();
    for (i, call) in graph.calls.iter().enumerate() {
        if only.is_some_and(|deps| !deps.contains(&call.name)) {
            continue;
        }
        let mut names = actuals(call);
        for (j, local) in call.implementation.bindings.iter().enumerate() {
            let value = rename(&local.value, &names)?;
            let name = if local.name == call.contract.result.name {
                call.name.clone()
            } else {
                format!("__pg_local_{i}_{j}")
            };
            bindings.push(json!({"name": name,"value":value}));
            names.insert(local.name.clone(), name);
        }
    }
    Ok(bindings)
}

fn problem(spec: Value, bindings: Vec<Value>) -> Problem {
    let bytes = |v: &Value| serde_json::to_vec(v).map_err(|e| e.to_string());
    Ok((
        bytes(&spec)?,
        bytes(&json!({"version":1,"bindings":bindings}))?,
    ))
}

fn conjunction(terms: &[Value]) -> Value {
    if let [term] = terms {
        return term.clone();
    }
    let (left, right) = terms.split_at(terms.len() / 2);
    json!({"and":[conjunction(left),conjunction(right)]})
}

// Check concrete argument expressions, never assume a predecessor's contract
// while proving that this call's inputs are defined and within its domain.
pub(super) fn site(graph: &Graph, call: &Call, deps: &[String]) -> Problem {
    let mut bindings = inline(graph, Some(deps))?;
    let mut outputs = Vec::new();
    let mut names = Names::new();
    let mut terms = Vec::new();
    for (i, (formal, actual)) in call.contract.inputs.iter().zip(&call.arguments).enumerate() {
        let name = format!("__pg_arg_{i}");
        bindings.push(json!({"name":name,"value":{"ref":actual}}));
        outputs.push(json!({"name":name,"type":formal.ty}));
        terms.push(json!({"defined":{"ref":name}}));
        names.insert(formal.name.clone(), name);
    }
    terms.push(rename(&call.contract.requires, &names)?);
    problem(
        json!({"version":1,"scope":graph.scope,"inputs":graph.inputs,"outputs":outputs,
        "requirements":[{"id":call.contract.id,"revision":call.contract.revision,
        "description":format!("Every argument to {} is defined and satisfies its precondition.",call.name),
        "required":true,"approved":call.contract.approved,"assert":conjunction(&terms)}]}),
        bindings,
    )
}

pub(super) fn concrete(graph: &Graph) -> Problem {
    let mut bindings = inline(graph, None)?;
    bindings.extend(graph.bindings.iter().map(|b| json!(b)));
    problem(
        json!({"version":1,"scope":graph.scope,"inputs":graph.inputs,
        "outputs":graph.outputs,"requirements":graph.requirements}),
        bindings,
    )
}

pub(super) fn downstream(graph: &Graph, identity: &str) -> Problem {
    let mut inputs: Vec<_> = graph.inputs.iter().map(|f| json!(f)).collect();
    let mut terms = Vec::new();
    for call in &graph.calls {
        inputs.push(json!({"name":call.name,"type":call.contract.result.ty}));
        let mut names = actuals(call);
        names.insert(call.contract.result.name.clone(), call.name.clone());
        // Arbitrary abstract parents may be outside a child's domain.
        // Every concrete tuple has already passed both obligations.
        let admitted = rename(&call.contract.requires, &names)?;
        let guarantee = rename(&call.contract.ensures, &names)?;
        terms.push(json!({"if":[admitted, guarantee, {"bool":false}]}));
    }
    let claims: Vec<_> = graph
        .requirements
        .iter()
        .map(|r| {
            let mut claim = json!(r);
            claim["when"] = json!({"and":[{"ref":"__pg_posts"},r.when]});
            claim
        })
        .collect();
    let scope = format!(
        "{}\nCall graph contracts and wiring SHA-256 {identity}",
        graph.scope
    );
    problem(
        json!({"version":1,"scope":scope,"inputs":inputs,"outputs":graph.outputs,
        "definitions":[
          {"name":"__pg_relation","value":conjunction(&terms)},
          {"name":"__pg_posts","value":{"if":[
            {"defined":{"ref":"__pg_relation"}},{"ref":"__pg_relation"},{"bool":false}
          ]}}
        ],
        "requirements":claims}),
        graph.bindings.iter().map(|b| json!(b)).collect(),
    )
}
