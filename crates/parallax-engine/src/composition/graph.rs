//! Contract composition over a finite DAG of unconditional, typed calls.
pub mod assemble;
pub mod discover;
pub mod evidence;
mod input;
pub mod interface;
mod lower;

use std::collections::BTreeMap;

use serde::Serialize;

use self::input::Graph;
use super::{digest, BlockedClaim};
use crate::{
    policy::{Decision, Outcome},
    verify::{verify, verify_cached, CacheOptions, Report},
};

#[derive(Debug, Serialize)]
pub struct CallReport {
    pub name: String,
    pub arguments: Vec<String>,
    pub dependencies: Vec<String>,
    pub contract_sha256: String,
    pub implementation_sha256: String,
    pub callee: Report,
    pub precondition: Report,
}

#[derive(Debug, Serialize)]
pub struct GraphReport {
    pub version: u32,
    pub target: &'static str,
    pub graph_sha256: String,
    pub contracts_sha256: String,
    pub decision: Decision,
    pub exit_code: u8,
    pub calls: Vec<CallReport>,
    /// V2 only. Map a site with copied implementation evidence to the site that ran it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub callee_origins: Option<BTreeMap<String, String>>,
    pub abstract_caller: Option<Report>,
    pub concrete_caller: Option<Report>,
    pub blocked: Vec<BlockedClaim>,
}

fn encode(value: &impl Serialize) -> Result<Vec<u8>, String> {
    serde_json::to_vec(value).map_err(|e| e.to_string())
}

// All prerequisites are required. Retain every report even after a fault,
// and apply the usual precedence across independent sites.
fn merge(a: Decision, b: Decision) -> Decision {
    use Decision::*;
    match (a, b) {
        (Error, _) | (_, Error) => Error,
        (Fail, _) | (_, Fail) => Fail,
        (Incomplete, _) | (_, Incomplete) => Incomplete,
        _ => Pass,
    }
}

/// Prove each contract and its concrete applicability before introducing
/// independent abstract results. Only the final abstract proof may be reused.
pub async fn check(
    bytes: &[u8],
    timeout_ms: u64,
    options: Option<CacheOptions<'_>>,
    refine: bool,
) -> Result<GraphReport, String> {
    run(bytes, timeout_ms, options, refine, false).await
}

/// Check each site independently, sharing only successful, byte-identical
/// implementation proofs within this invocation. Emits graph report v2.
pub async fn check_shared(
    bytes: &[u8],
    timeout_ms: u64,
    options: Option<CacheOptions<'_>>,
    refine: bool,
) -> Result<GraphReport, String> {
    if options.is_some_and(|opts| opts.fresh) {
        return Err("forced fresh verification cannot share implementation proofs".into());
    }
    run(bytes, timeout_ms, options, refine, true).await
}

async fn run(
    bytes: &[u8],
    timeout_ms: u64,
    options: Option<CacheOptions<'_>>,
    refine: bool,
    share: bool,
) -> Result<GraphReport, String> {
    let graph = Graph::parse(bytes)?;
    let mut callee_origins = share.then(BTreeMap::new);
    let mut proven = BTreeMap::new();
    let mut calls: Vec<CallReport> = Vec::new();
    let mut decision = Decision::Pass;
    for call in &graph.calls {
        let dependencies = graph.dependencies(call);
        let implementation = encode(&call.implementation)?;
        let implementation_sha256 = digest(&implementation);
        let contract = call.contract.spec()?;
        // The universal implementation obligation has no actual arguments.
        // Never reuse the concrete site proof, which depends on its ancestors.
        let callee = if let Some(origins) = &mut callee_origins {
            let key = (contract, implementation);
            if let Some(&index) = proven.get(&key) {
                let source: &CallReport = &calls[index];
                origins.insert(call.name.clone(), source.name.clone());
                source.callee.clone()
            } else {
                let result = verify(&key.0, &key.1, timeout_ms).await?;
                if result.decision == Decision::Pass {
                    proven.insert(key, calls.len());
                }
                result
            }
        } else {
            verify(&contract, &implementation, timeout_ms).await?
        };
        let (spec, model) = lower::site(&graph, call, &dependencies)?;
        let precondition = verify(&spec, &model, timeout_ms).await?;
        decision = merge(decision, merge(callee.decision, precondition.decision));
        calls.push(CallReport {
            name: call.name.clone(),
            arguments: call.arguments.clone(),
            dependencies,
            contract_sha256: digest(&encode(&call.contract)?),
            implementation_sha256,
            callee,
            precondition,
        });
    }
    // The caller assumes all contracts jointly. Bind the entire sorted wiring
    // and typed contracts, excluding only the freshly checked implementations.
    let assumptions: Vec<_> = calls
        .iter()
        .map(|c| (&c.name, &c.arguments, &c.contract_sha256))
        .collect();
    let contracts_sha256 = digest(&encode(&assumptions)?);
    let mut abstract_caller = None;
    let mut concrete_caller = None;
    let mut blocked = Vec::new();
    if decision == Decision::Pass {
        let (spec, model) = lower::downstream(&graph, &contracts_sha256)?;
        let report = match options {
            Some(opts) => verify_cached(&spec, &model, timeout_ms, opts).await?,
            None => verify(&spec, &model, timeout_ms).await?,
        };
        decision = match report.decision {
            Decision::Fail if refine => {
                let (spec, model) = lower::concrete(&graph)?;
                let concrete = verify(&spec, &model, timeout_ms).await?;
                let actual = concrete.decision;
                concrete_caller = Some(concrete);
                actual
            }
            Decision::Fail => Decision::Incomplete,
            other => other,
        };
        abstract_caller = Some(report);
    } else {
        blocked = blocked_claims(graph);
    }
    Ok(GraphReport {
        version: if share { 2 } else { 1 },
        callee_origins,
        target: "call_graph",
        graph_sha256: digest(bytes),
        contracts_sha256,
        decision,
        exit_code: decision.exit_code(),
        calls,
        abstract_caller,
        concrete_caller,
        blocked,
    })
}

fn blocked_claims(graph: Graph) -> Vec<BlockedClaim> {
    graph
        .requirements
        .into_iter()
        .map(|req| BlockedClaim {
            id: req.id,
            revision: req.revision,
            approved: req.approved,
            required: req.required,
            outcome: Outcome::NotRun,
            reason: "Unproven implementation or call-site precondition",
        })
        .collect()
}
