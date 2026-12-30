//! Check one total call against an approved contract, then reason about all
//! return values permitted by that contract. Only caller proofs may be reused.

pub mod evidence;
pub mod graph;
mod lowering;

use lowering::{Caller, Contract};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{
    policy::{Decision, Outcome},
    verify::{verify, verify_cached, CacheOptions, Report},
};

#[derive(Debug, Serialize)]
pub struct CompositionReport {
    pub version: u32,
    pub target: &'static str,
    pub decision: Decision,
    pub exit_code: u8,
    pub diagnostic: Option<String>,
    pub contract_sha256: String,
    pub callee_sha256: String,
    pub caller_sha256: String,
    /// Identifies the abstract obligation, never a transferable proof token.
    pub caller_obligation_sha256: Option<String>,
    pub callee: Report,
    pub precondition: Report,
    pub abstract_caller: Option<Report>,
    pub concrete_caller: Option<Report>,
    pub blocked: Vec<BlockedClaim>,
}

#[derive(Debug, Serialize)]
pub struct BlockedClaim {
    pub id: String,
    pub revision: u32,
    pub required: bool,
    pub approved: bool,
    pub outcome: Outcome,
    pub reason: &'static str,
}

/// Check a contract, a model v1 implementing it, and a caller with one call site.
/// Any abstract counterexample may be unreachable in the implementation.
pub async fn check(
    contract: &[u8],
    callee: &[u8],
    caller: &[u8],
    timeout_ms: u64,
) -> Result<CompositionReport, String> {
    check_with(contract, callee, caller, timeout_ms, None, false).await
}

/// Prerequisites are always fresh. Refinement can discharge a spurious abstract
/// counterexample only by verifying the exact caller against the implementation.
pub async fn check_with(
    contract: &[u8],
    implementation: &[u8],
    caller: &[u8],
    timeout_ms: u64,
    options: Option<CacheOptions<'_>>,
    refine: bool,
) -> Result<CompositionReport, String> {
    let contract_sha256 = digest(contract);
    let callee_sha256 = digest(implementation);
    let caller_sha256 = digest(caller);
    let contract: Contract =
        serde_json::from_slice(contract).map_err(|e| format!("invalid contract: {e}"))?;
    let caller: Caller =
        serde_json::from_slice(caller).map_err(|e| format!("invalid caller: {e}"))?;
    lowering::validate(&contract, &caller)?;

    // The two prerequisites are independent. Keep both reports so even a
    // faulty implementation cannot hide an invalid call site.
    let callee = verify(
        &lowering::implementation(&contract)?,
        implementation,
        timeout_ms,
    )
    .await?;
    let (spec, model) = lowering::precondition(&contract, &caller)?;
    let precondition = verify(&spec, &model, timeout_ms).await?;

    // INVARIANT: assuming the postcondition before both proofs pass can turn
    // an impossible return value into a vacuous proof of every caller property.
    let abstract_caller =
        if callee.decision == Decision::Pass && precondition.decision == Decision::Pass {
            let (spec, model) = lowering::downstream(&contract, &caller, &contract_sha256)?;
            Some(match options {
                None => verify(&spec, &model, timeout_ms).await?,
                Some(opts) => verify_cached(&spec, &model, timeout_ms, opts).await?,
            })
        } else {
            None
        };
    let concrete_caller = if refine
        && abstract_caller
            .as_ref()
            .is_some_and(|r| r.decision == Decision::Fail)
    {
        let (spec, model) = lowering::concrete(&caller, implementation)?;
        Some(verify(&spec, &model, timeout_ms).await?)
    } else {
        None
    };
    let (decision, diagnostic) = classify(
        callee.decision,
        precondition.decision,
        abstract_caller.as_ref().map(|r| r.decision),
        concrete_caller.as_ref().map(|r| r.decision),
    );
    let caller_obligation_sha256 = abstract_caller
        .as_ref()
        .and_then(|report| {
            report.solver_version.as_deref().map(|solver| {
                obligation(
                    &contract_sha256,
                    &caller_sha256,
                    &report.spec_sha256,
                    &report.model_sha256,
                    report.engine_version,
                    solver,
                    report.timeout_ms,
                )
            })
        })
        .transpose()?;
    // Keep the complete caller manifest visible even when no downstream
    // query is legal. Otherwise prerequisite failures could hide missing work.
    let blocked = if abstract_caller.is_none() {
        blocked(caller)
    } else {
        Vec::new()
    };
    Ok(CompositionReport {
        version: 1,
        target: "single_call_contract",
        decision,
        exit_code: decision.exit_code(),
        diagnostic: diagnostic.map(str::to_owned),
        contract_sha256,
        callee_sha256,
        caller_sha256,
        caller_obligation_sha256,
        callee,
        precondition,
        abstract_caller,
        concrete_caller,
        blocked,
    })
}

fn blocked(caller: Caller) -> Vec<BlockedClaim> {
    caller
        .requirements
        .into_iter()
        .map(|claim| BlockedClaim {
            id: claim.id,
            revision: claim.revision,
            approved: claim.approved,
            required: claim.required,
            outcome: Outcome::NotRun,
            reason: "Unproven callee guarantee or call-site precondition",
        })
        .collect()
}

fn classify(
    callee: Decision,
    site: Decision,
    caller: Option<Decision>,
    concrete: Option<Decision>,
) -> (Decision, Option<&'static str>) {
    use Decision::*;
    if let Some(actual) = concrete {
        return (
            actual,
            Some("Contract alone was insufficient. Decision uses the inlined implementation."),
        );
    }
    if let Some(abstract_decision) = caller {
        return match abstract_decision {
            Fail => (
                Incomplete,
                Some("The contract permits an abstract counterexample. Concrete reachability has not been established."),
            ),
            decision => (decision, None),
        };
    }
    // Preserve the strict ordering even if one prerequisite times out
    // while the other produces a confirmed counterexample.
    let decision = match (callee, site) {
        (Error, _) | (_, Error) => Error,
        (Fail, _) | (_, Fail) => Fail,
        _ => Incomplete,
    };
    (
        decision,
        Some("Caller proof skipped because a prerequisite did not pass."),
    )
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn obligation(
    contract: &str,
    caller: &str,
    spec: &str,
    model: &str,
    engine: &str,
    solver: &str,
    timeout_ms: u64,
) -> Result<String, String> {
    // The caller can rely only on the checked contract. An implementation-only
    // edit therefore changes the callee identity but not this downstream key.
    let bytes = serde_json::to_vec(&(
        "single_call_contract/v1",
        contract,
        caller,
        spec,
        model,
        engine,
        solver,
        timeout_ms,
        // The logical obligation is independent of shared versus sliced encoding.
    ))
    .map_err(|e| e.to_string())?;
    Ok(digest(&bytes))
}
