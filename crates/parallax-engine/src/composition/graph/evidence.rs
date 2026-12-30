//! Reconstruct every site before trusting any caller conclusion in a saved DAG.
use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{json, Value};

use super::{blocked_claims, digest, encode, input::Graph, lower, merge};
use crate::{
    composition::evidence::{decision_name, Stage},
    policy::Decision,
    verify::evidence::parse_document,
};

/// The replay is a diagnostic. Each stage preserves its own decision and checks.
#[derive(Debug, Serialize)]
pub struct Audit {
    pub version: u32,
    pub target: &'static str,
    pub graph_sha256: String,
    pub report_sha256: String,
    pub timeout_ms: u64,
    pub refine: bool,
    pub release_authority: bool,
    pub saved_decision: Option<String>,
    pub exit_code: u8,
    pub stages: Vec<Stage>,
    pub diagnostic: Option<String>,
}

/// Audit a call_graph v1 report using a caller-supplied graph and settings.
/// Neither proof stores nor saved queries are used as sources of solver input.
pub async fn audit(report: &[u8], graph: &[u8], timeout_ms: u64, refine: bool) -> Audit {
    run_audit(report, graph, timeout_ms, refine, false).await
}

/// Replay every v2 implementation independently, including copies of earlier proofs.
pub async fn audit_shared(report: &[u8], graph: &[u8], timeout_ms: u64, refine: bool) -> Audit {
    run_audit(report, graph, timeout_ms, refine, true).await
}

async fn run_audit(
    report: &[u8],
    graph: &[u8],
    timeout_ms: u64,
    refine: bool,
    share: bool,
) -> Audit {
    let mut result = Audit {
        version: 1,
        target: "graph_evidence_replay",
        graph_sha256: digest(graph),
        report_sha256: digest(report),
        timeout_ms,
        refine,
        release_authority: false,
        saved_decision: None,
        exit_code: 2,
        stages: Vec::new(),
        diagnostic: None,
    };
    match result.run(report, graph, share).await {
        Ok(()) => result.exit_code = 0,
        Err(reason) => result.diagnostic = Some(reason),
    }
    result
}

impl Audit {
    async fn stage(
        &mut self,
        object: &mut Value,
        call: Option<&str>,
        key: &str,
        spec: &[u8],
        model: &[u8],
    ) -> Result<Decision, String> {
        let mut stage = Stage::check(object, key, spec, model, self.timeout_ms).await?;
        if let Some(name) = call {
            stage.name = format!("{name}.{key}");
        }
        let result = stage.decision(&mut self.exit_code);
        self.stages.push(stage);
        result
    }

    async fn run(&mut self, report: &[u8], bytes: &[u8], share: bool) -> Result<(), String> {
        let mut saved = parse_document(report)?;
        let version = if share { 2 } else { 1 };
        if saved["target"] != "call_graph"
            || saved["version"] != version
            || saved["graph_sha256"] != self.graph_sha256
        {
            return Err("graph identity, target or version mismatch".into());
        }
        self.saved_decision = Some(decision_name(&saved)?.to_owned());
        let graph = Graph::parse(bytes)?;
        let calls = saved.get_mut("calls").ok_or("missing calls")?.take();
        let mut calls = match calls {
            Value::Array(calls) if calls.len() == graph.calls.len() => calls,
            _ => return Err("call count mismatch".into()),
        };
        if share {
            check_origins(
                &graph,
                &calls,
                saved
                    .as_object_mut()
                    .and_then(|s| s.remove("callee_origins")),
            )?;
        }
        let mut decision = Decision::Pass;
        let mut assumptions = Vec::new();
        for (record, call) in calls.iter_mut().zip(&graph.calls) {
            let dependencies = graph.dependencies(call);
            let implementation = encode(&call.implementation)?;
            let contract_sha256 = digest(&encode(&call.contract)?);
            if record["name"] != call.name
                || record["dependencies"] != json!(dependencies)
                || record["arguments"] != json!(call.arguments)
                || record["implementation_sha256"] != digest(&implementation)
                || record["contract_sha256"] != contract_sha256
                || record.as_object().map(|r| r.len()) != Some(7)
            {
                return Err(format!("incorrect call metadata for {}", call.name));
            }
            assumptions.push((&call.name, &call.arguments, contract_sha256));
            let callee = self
                .stage(
                    record,
                    Some(&call.name),
                    "callee",
                    &call.contract.spec()?,
                    &implementation,
                )
                .await?;
            let (spec, model) = lower::site(&graph, call, &dependencies)?;
            let site = self
                .stage(record, Some(&call.name), "precondition", &spec, &model)
                .await?;
            decision = merge(decision, merge(callee, site));
        }
        let contracts = digest(&encode(&assumptions)?);
        let mut blocked = Vec::new();
        if decision == Decision::Pass {
            let (spec, model) = lower::downstream(&graph, &contracts)?;
            let abstract_decision = self
                .stage(&mut saved, None, "abstract_caller", &spec, &model)
                .await?;
            decision = match abstract_decision {
                Decision::Fail if self.refine => {
                    let (spec, model) = lower::concrete(&graph)?;
                    self.stage(&mut saved, None, "concrete_caller", &spec, &model)
                        .await?
                }
                Decision::Fail => Decision::Incomplete,
                other => other,
            };
        } else {
            blocked = blocked_claims(graph);
        }
        // Every checked nested object was removed. Unchecked stages must be
        // explicitly null and the complete blocked list must survive unchanged.
        let expected = json!({
            "version":version,"target":"call_graph","graph_sha256":self.graph_sha256,
            "contracts_sha256":contracts,"decision":decision,"exit_code":decision.exit_code(),
            "calls":null,"abstract_caller":null,"concrete_caller":null,"blocked":blocked,
        });
        if saved != expected {
            return Err("graph identity, stages, blocked claims or verdict differ".into());
        }
        Ok(())
    }
}

// Check consistency only. The regular stage audits below must still establish
// each saved decision and re-solve every obligation from the original graph.
fn check_origins(graph: &Graph, records: &[Value], saved: Option<Value>) -> Result<(), String> {
    let mut expected = BTreeMap::new();
    let mut first = BTreeMap::new();
    for (call, record) in graph.calls.iter().zip(records) {
        let key = (call.contract.spec()?, encode(&call.implementation)?);
        let evidence = &record["callee"];
        if let Some(&(origin, proof)) = first.get(&key) {
            if evidence != proof {
                return Err(format!("shared proof differs at {}", call.name));
            }
            expected.insert(&call.name, origin);
        } else if evidence["decision"] == "pass" {
            first.insert(key, (&call.name, evidence));
        }
    }
    if saved != Some(json!(expected)) {
        return Err("incorrect callee origins".into());
    }
    Ok(())
}
