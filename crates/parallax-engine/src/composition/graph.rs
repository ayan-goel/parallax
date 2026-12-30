//! Contract composition over a finite DAG of unconditional, typed calls.
pub mod assemble;
pub mod discover;
pub mod evidence;
mod input;
mod lower;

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
    let graph = Graph::parse(bytes)?;
    let mut calls = Vec::new();
    let mut decision = Decision::Pass;
    for call in &graph.calls {
        let dependencies = graph.dependencies(call);
        let implementation = encode(&call.implementation)?;
        let callee = verify(&call.contract.spec()?, &implementation, timeout_ms).await?;
        let (spec, model) = lower::site(&graph, call, &dependencies)?;
        let precondition = verify(&spec, &model, timeout_ms).await?;
        decision = merge(decision, merge(callee.decision, precondition.decision));
        calls.push(CallReport {
            name: call.name.clone(),
            arguments: call.arguments.clone(),
            dependencies,
            contract_sha256: digest(&encode(&call.contract)?),
            implementation_sha256: digest(&implementation),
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
        version: 1,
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
