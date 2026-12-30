//! Rebuild the single-call proof chain from the original files. The supplied
//! report never chooses what model to check or when to permit refinement.
use serde::Serialize;
use serde_json::{json, Value};

use super::{blocked, classify, digest, lowering, obligation, Caller, Contract};
use crate::{policy::Decision, verify::evidence as model};

/// Diagnostic over one single-call report. A consistent audit can reproduce
/// a failed or incomplete decision and has no release authority.
#[derive(Debug, Serialize)]
pub struct Audit {
    pub version: u32,
    pub target: &'static str,
    pub exit_code: u8,
    pub release_authority: bool,
    pub report_sha256: String,
    pub contract_sha256: String,
    pub callee_sha256: String,
    pub caller_sha256: String,
    pub timeout_ms: u64,
    pub refine: bool,
    pub saved_decision: Option<String>,
    pub diagnostic: Option<String>,
    pub stages: Vec<Stage>,
}

/// The nested digest identifies the compact, reserialized model report.
#[derive(Debug, Serialize)]
pub struct Stage {
    pub name: String,
    pub audit: model::Audit,
}

/// Replay a `single_call_contract` v1 report using the caller's original
/// refinement choice and per-query budget. Never open the proof cache.
pub async fn audit(
    report: &[u8],
    contract: &[u8],
    callee: &[u8],
    caller: &[u8],
    timeout_ms: u64,
    refine: bool,
) -> Audit {
    let mut result = Audit {
        version: 1,
        target: "single_call_evidence_replay",
        exit_code: 2,
        release_authority: false,
        report_sha256: digest(report),
        contract_sha256: digest(contract),
        callee_sha256: digest(callee),
        caller_sha256: digest(caller),
        timeout_ms,
        refine,
        saved_decision: None,
        diagnostic: None,
        stages: Vec::new(),
    };
    match result.run(report, contract, callee, caller).await {
        Ok(()) => result.exit_code = 0,
        Err(reason) => result.diagnostic = Some(reason),
    }
    result
}

impl Audit {
    async fn run(
        &mut self,
        bytes: &[u8],
        contract: &[u8],
        callee: &[u8],
        caller: &[u8],
    ) -> Result<(), String> {
        if bytes.len() > 16 * 1024 * 1024
            || [contract, callee, caller]
                .iter()
                .any(|v| v.len() > 1024 * 1024)
        {
            return Err("evidence or input exceeds byte limit".into());
        }
        let mut saved = model::parse_document(bytes)?;
        if saved["version"] != 1
            || saved["target"] != "single_call_contract"
            || saved["contract_sha256"] != self.contract_sha256
            || saved["callee_sha256"] != self.callee_sha256
            || saved["caller_sha256"] != self.caller_sha256
        {
            return Err("composition type, version or input digest mismatch".into());
        }
        // Text consumers display the saved decision even on invalid reports.
        self.saved_decision = Some(decision_name(&saved)?.to_owned());
        let contract: Contract = serde_json::from_slice(contract).map_err(|e| e.to_string())?;
        let caller: Caller = serde_json::from_slice(caller).map_err(|e| e.to_string())?;
        lowering::validate(&contract, &caller)?;

        let implementation = self
            .stage(
                &mut saved,
                "callee",
                &lowering::implementation(&contract)?,
                callee,
            )
            .await?;
        let (spec, model) = lowering::precondition(&contract, &caller)?;
        let site = self
            .stage(&mut saved, "precondition", &spec, &model)
            .await?;

        let mut abstract_decision = None;
        let mut concrete = None;
        let mut key = None;
        let mut skipped = Vec::new();
        if implementation == Decision::Pass && site == Decision::Pass {
            let (spec, model) = lowering::downstream(&contract, &caller, &self.contract_sha256)?;
            let solver = saved["abstract_caller"]["solver_version"]
                .as_str()
                .ok_or("missing abstract solver identity")?;
            key = Some(obligation(
                &self.contract_sha256,
                &self.caller_sha256,
                &digest(&spec),
                &digest(&model),
                env!("CARGO_PKG_VERSION"),
                solver,
                self.timeout_ms,
            )?);
            let decision = self
                .stage(&mut saved, "abstract_caller", &spec, &model)
                .await?;
            abstract_decision = Some(decision);
            if self.refine && decision == Decision::Fail {
                let (spec, model) = lowering::concrete(&caller, callee)?;
                concrete = Some(
                    self.stage(&mut saved, "concrete_caller", &spec, &model)
                        .await?,
                );
            }
        } else {
            skipped = blocked(caller);
        }
        // The audit removes only reports it has checked. Compare the complete
        // remainder so a missing null, extra stage or omitted blocked ID fails.
        let (decision, diagnostic) = classify(implementation, site, abstract_decision, concrete);
        let expected = json!({
            "version":1, "target":"single_call_contract",
            "contract_sha256":self.contract_sha256, "callee_sha256":self.callee_sha256,
            "caller_sha256":self.caller_sha256, "caller_obligation_sha256":key,
            "decision":decision, "exit_code":decision.exit_code(), "diagnostic":diagnostic,
            "blocked":skipped, "callee":null, "precondition":null,
            "abstract_caller":null, "concrete_caller":null,
        });
        if saved != expected {
            return Err(
                "composition wrapper, stage selection or obligation identity mismatch".into(),
            );
        }
        Ok(())
    }

    async fn stage(
        &mut self,
        saved: &mut Value,
        name: &'static str,
        spec: &[u8],
        model: &[u8],
    ) -> Result<Decision, String> {
        let stage = Stage::check(saved, name, spec, model, self.timeout_ms).await?;
        let result = stage.decision(&mut self.exit_code);
        self.stages.push(stage);
        result
    }
}

impl Stage {
    pub(super) async fn check(
        saved: &mut Value,
        name: &str,
        spec: &[u8],
        model: &[u8],
        timeout_ms: u64,
    ) -> Result<Self, String> {
        let report = saved
            .get_mut(name)
            .ok_or_else(|| format!("missing {name}"))?
            .take();
        // Only the abstract caller can have a sliced or reused proof.
        if name != "abstract_caller" && report["version"] != 1 {
            return Err(format!("expected fresh v1 evidence for {name}"));
        }
        decision_name(&report)?;
        let bytes = serde_json::to_vec(&report).map_err(|e| e.to_string())?;
        let audit = model::audit(&bytes, spec, model, timeout_ms).await;
        Ok(Self {
            name: name.into(),
            audit,
        })
    }

    pub(super) fn decision(&self, exit_code: &mut u8) -> Result<Decision, String> {
        if self.audit.exit_code != 0 {
            *exit_code = self.audit.exit_code;
            return Err(format!("{} evidence did not replay", self.name));
        }
        // Only use a saved decision after the model audit has reconstructed
        // its policy from checked outcomes and the exact manifest.
        match self.audit.saved_decision.as_deref().unwrap_or_default() {
            "pass" => Ok(Decision::Pass),
            "fail" => Ok(Decision::Fail),
            "incomplete" => Ok(Decision::Incomplete),
            _ => Err(format!("unsupported {} decision", self.name)),
        }
    }
}

pub(super) fn decision_name(report: &Value) -> Result<&str, String> {
    match report["decision"].as_str() {
        Some(name @ ("pass" | "fail" | "incomplete" | "error")) => Ok(name),
        _ => Err("invalid saved decision".into()),
    }
}
