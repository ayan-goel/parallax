//! Structural comparison only. This grammar never hands caller tokens to rustc.
use std::collections::{BTreeMap, BTreeSet};

use parallax_engine::{
    composition::graph::interface::{wiring, Wiring},
    ir::Type,
};
use serde::Serialize;
use serde_json::{json, Value};
use syn::{
    braced, parenthesized,
    parse::{ParseStream, Parser},
    Error, Result, Token,
};

use crate::{
    digest,
    parse::{location, name, tokens},
};

#[derive(Serialize)]
struct Call {
    name: String,
    contract: String,
    arguments: Vec<String>,
    line: usize,
    column: usize,
}

struct Caller {
    function: String,
    calls: Vec<Call>,
    returned: String,
    implicit_return_site: bool,
    edges: BTreeSet<[String; 2]>,
}

fn ty(input: ParseStream) -> Result<Type> {
    let id = name(input)?;
    match id.to_string().as_str() {
        "u64" => Ok(Type::U64),
        "bool" => Ok(Type::Bool),
        _ => Err(Error::new(id.span(), "expected u64 or bool")),
    }
}

fn caller(stream: ParseStream, expected: &Wiring) -> Result<Caller> {
    stream.parse::<Token![pub]>()?;
    stream.parse::<Token![fn]>()?;
    let function = name(stream)?.to_string();
    if expected.contracts.contains_key(&function) {
        return Err(stream.error("caller cannot be its own helper"));
    }
    let params;
    parenthesized!(params in stream);
    let mut scope = BTreeMap::new();
    for field in &expected.inputs {
        let param = name(&params)?;
        if param != field.name || expected.contracts.contains_key(&field.name) {
            return Err(Error::new(
                param.span(),
                "parameter differs from graph or shadows helper",
            ));
        }
        params.parse::<Token![:]>()?;
        if ty(&params)? != field.ty {
            return Err(params.error("wrong parameter type"));
        }
        scope.insert(field.name.clone(), field.ty);
        if !params.is_empty() {
            params.parse::<Token![,]>()?;
        }
    }
    if !params.is_empty() {
        return Err(params.error("unexpected parameter"));
    }
    stream.parse::<Token![->]>()?;
    if ty(stream)? != expected.result {
        return Err(stream.error("wrong caller return type"));
    }
    let body;
    braced!(body in stream);
    let mut sites = BTreeSet::new();
    let mut calls = Vec::new();
    let mut edges = BTreeSet::new();
    let implicit_return_site;
    loop {
        let tail = !body.peek(Token![let]);
        if tail && !body.peek2(syn::token::Paren) {
            implicit_return_site = false;
            break;
        }
        if calls.len() >= 16 {
            return Err(body.error("graph v1 permits at most 16 call sites"));
        }
        let (site, span) = if tail {
            // A direct tail call has no local. The sole graph output supplies
            // its site name, never its helper or the arguments to compare.
            (expected.returned.clone(), body.span())
        } else {
            body.parse::<Token![let]>()?;
            let local = name(&body)?;
            body.parse::<Token![=]>()?;
            (local.to_string(), local.span())
        };
        if scope.contains_key(&site) || expected.contracts.contains_key(&site) || site == function {
            return Err(Error::new(span, "shadowed call or helper"));
        }
        let helper = name(&body)?;
        let contract = helper.to_string();
        let signature = expected
            .contracts
            .get(&contract)
            .ok_or_else(|| Error::new(helper.span(), "unknown graph helper"))?;
        let args;
        parenthesized!(args in body);
        let mut arguments = Vec::new();
        for formal in &signature.arguments {
            let arg = name(&args)?;
            let actual = arg.to_string();
            if scope.get(&actual) != Some(formal) {
                return Err(Error::new(
                    arg.span(),
                    "argument is unavailable or has the wrong type",
                ));
            }
            if sites.contains(&actual) {
                edges.insert([actual.clone(), site.clone()]);
            }
            arguments.push(actual);
            if !args.is_empty() {
                args.parse::<Token![,]>()?;
            }
        }
        if !args.is_empty() {
            return Err(args.error("unexpected call argument"));
        }
        if !tail {
            body.parse::<Token![;]>()?;
        }
        // Publish the binding only after all its arguments are resolved. A
        // reference can never silently refer to a later or recursive call.
        scope.insert(site.clone(), signature.result);
        sites.insert(site.clone());
        let pos = helper.span().start();
        calls.push(Call {
            name: site,
            contract,
            arguments,
            line: pos.line,
            column: pos.column + 1,
        });
        if tail {
            implicit_return_site = true;
            break;
        }
    }
    let returned = if implicit_return_site {
        expected.returned.clone()
    } else {
        name(&body)?.to_string()
    };
    if !sites.contains(&returned)
        || scope.get(&returned) != Some(&expected.result)
        || !body.is_empty()
    {
        return Err(body.error("expected a single returned call result"));
    }
    Ok(Caller {
        function,
        calls,
        returned,
        implicit_return_site,
        edges,
    })
}

fn differences(expected: &Wiring, observed: &Caller) -> Vec<Value> {
    let mut changes = Vec::new();
    let mut remaining: BTreeSet<_> = expected.calls.keys().collect();
    for call in &observed.calls {
        let name = &call.name;
        let Some(site) = expected.calls.get(name) else {
            changes.push(json!({"kind":"extra","site":name}));
            continue;
        };
        remaining.remove(name);
        if site.contract != call.contract {
            changes.push(json!({"kind":"contract","site":name,"expected":site.contract,"actual":call.contract}));
        }
        // An edge set alone cannot detect a swap or a repeated argument.
        if site.arguments != call.arguments {
            changes.push(json!({"kind":"arguments","site":name,"expected":site.arguments,"actual":call.arguments}));
        }
    }
    for name in remaining {
        changes.push(json!({"kind":"missing","site":name}));
    }
    if expected.returned != observed.returned {
        changes
            .push(json!({"kind":"return","expected":expected.returned,"actual":observed.returned}));
    }
    changes
}

fn parse(graph: &[u8], source: &[u8]) -> std::result::Result<(Caller, Vec<Value>), String> {
    let expected = wiring(graph)?;
    if !(1..=16).contains(&expected.inputs.len()) {
        return Err("expected 1 to 16 caller inputs".into());
    }
    let parser = |stream: ParseStream| caller(stream, &expected);
    let observed = parser
        .parse2(tokens(source)?)
        .map_err(|e| location(e.span(), e))?;
    let changes = differences(&expected, &observed);
    Ok((observed, changes))
}

/// Inspect a single straight-line caller against an explicit graph. A match
/// cannot confirm external name resolution, helper behavior or source coverage.
pub fn inspect_calls(graph: &[u8], source: &[u8]) -> Value {
    let mut result = json!({
        "version":1,"target":"rust_call_inspection","source_sha256":digest(source),
        "graph_sha256":digest(graph),"release_authority":false,"full_check_required":true,
        "matches":false,"exit_code":2,"function":null,"calls":null,"edges":null,"returned":null,
        "implicit_return_site":null,"differences":null,"diagnostic":null,
    });
    match parse(graph, source) {
        Ok((observed, changes)) => {
            if changes.is_empty() {
                result["matches"] = true.into();
                result["exit_code"] = 0.into();
            }
            result["function"] = observed.function.into();
            result["calls"] = json!(observed.calls);
            result["edges"] = json!(observed.edges);
            result["returned"] = observed.returned.into();
            result["implicit_return_site"] = observed.implicit_return_site.into();
            result["differences"] = changes.into();
        }
        Err(reason) => result["diagnostic"] = reason.into(),
    }
    result
}
