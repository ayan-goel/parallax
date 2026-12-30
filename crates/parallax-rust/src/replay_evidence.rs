//! Regenerate a restricted source comparison from its original inputs. A
//! successful audit is a consistency check and never a new release decision.

use parallax_engine::{
    eval::Evaluator,
    verify::evidence::{self, Audit},
};
use serde::Serialize;
use serde_json::json;

use crate::{compiler, digest, Comparison, Outcome, Replay, Sample, Specification};

/// The nested audit describes the reserialized model evidence. The outer digest
/// identifies the exact original document, including whitespace and key order.
#[derive(Debug, Serialize)]
pub struct SourceAudit {
    pub version: u32,
    pub target: &'static str,
    pub release_authority: bool,
    pub report_sha256: String,
    pub exit_code: u8,
    pub saved_decision: Option<String>,
    pub inputs_match: bool,
    pub integrity: &'static str,
    pub model_audit: Option<Audit>,
    pub compiler_agreement: &'static str,
    pub compiled_replays: usize,
    pub diagnostic: Option<String>,
}

/// Audit a plain v1 `compare` report against exact source and specification
/// bytes. A baseline review or Git wrapper requires its own original inputs.
pub async fn audit_source(
    report: &[u8],
    spec: &[u8],
    base: &[u8],
    candidate: &[u8],
    timeout_ms: u64,
) -> SourceAudit {
    reconstruct(report, spec, base, candidate, timeout_ms, &mut |_| {})
        .await
        .0
}

// Retain validated observations for a subsequent compiled repair check. Never
// deserialize a saved document into a live Comparison or expose partial results.
pub(crate) async fn reconstruct(
    report: &[u8],
    spec: &[u8],
    base: &[u8],
    candidate: &[u8],
    timeout_ms: u64,
    observe: &mut evidence::Observer<'_>,
) -> (SourceAudit, Option<Comparison>) {
    let mut audit = SourceAudit {
        version: 1,
        target: "source_evidence_replay",
        release_authority: false,
        report_sha256: digest(report),
        exit_code: 2,
        saved_decision: None,
        inputs_match: false,
        integrity: "failed",
        model_audit: None,
        compiler_agreement: "not_checked",
        compiled_replays: 0,
        diagnostic: None,
    };
    match audit
        .run(report, spec, base, candidate, timeout_ms, observe)
        .await
    {
        Ok(pair) => {
            audit.exit_code = 0;
            (audit, Some(pair))
        }
        Err(reason) => {
            audit.diagnostic = Some(reason);
            (audit, None)
        }
    }
}

impl SourceAudit {
    async fn run(
        &mut self,
        report: &[u8],
        spec_bytes: &[u8],
        base: &[u8],
        candidate: &[u8],
        timeout_ms: u64,
        observe: &mut evidence::Observer<'_>,
    ) -> Result<Comparison, String> {
        if spec_bytes.len() > 1024 * 1024 || base.len() > 16384 || candidate.len() > 16384 {
            return Err("source or specification exceeds byte limit".into());
        }
        let mut saved = evidence::parse_document(report)?;
        if saved["target"] != "restricted_rust"
            || saved["version"] != 1
            || saved["report"]["version"] != 1
            || saved.get("review").is_some()
        {
            return Err("expected plain restricted_rust v1 with model evidence v1".into());
        }
        self.saved_decision = saved["decision"]
            .as_str()
            .filter(|d| matches!(*d, "pass" | "fail" | "incomplete" | "error"))
            .map(str::to_owned);
        let spec: Specification = serde_json::from_slice(spec_bytes).map_err(|e| e.to_string())?;
        let mut comparison = Comparison::new(&spec, spec_bytes, base, candidate);
        self.inputs_match = saved["spec_sha256"] == comparison.spec_sha256
            && saved["base"]["sha256"] == comparison.base.sha256
            && saved["candidate"]["sha256"] == comparison.candidate.sha256;
        if !self.inputs_match {
            return Err("specification or source digest mismatch".into());
        }
        // A historical report must pass the narrower source grammar on both
        // sides. Unknown versions cannot silently select the latest translator.
        comparison.frontend_version = match saved["frontend_version"].as_str() {
            Some(crate::FRONTEND) => crate::FRONTEND,
            Some(crate::GUARD_FRONTEND) => crate::GUARD_FRONTEND,
            Some(crate::PRIOR_FRONTEND) => crate::PRIOR_FRONTEND,
            _ => return Err("unsupported Rust frontend".into()),
        };
        let (base, candidate, model) = comparison.lower(&spec, base, candidate)?;
        if saved["frontend_version"] != comparison.frontend_version
            || saved["base"] != json!(comparison.base)
            || saved["candidate"] != json!(comparison.candidate)
            || saved["model"] != json!(model)
        {
            return Err("source metadata or generated model mismatch".into());
        }

        // Never use saved model text, solver commands or compiler arguments as
        // executable inputs. The model checker reconstructs the full obligations.
        let nested = saved["report"].take();
        let model_bytes = serde_json::to_vec(&model).map_err(|e| e.to_string())?;
        let nested_bytes = serde_json::to_vec(&nested).map_err(|e| e.to_string())?;
        let checked =
            evidence::audit_observing(&nested_bytes, spec_bytes, &model_bytes, timeout_ms, observe)
                .await;
        let code = checked.exit_code;
        self.model_audit = Some(checked);
        if code != 0 {
            self.exit_code = code;
            return Err("model evidence did not replay".into());
        }

        // Use the saved, concretely checked assignments in the original order.
        // Fresh Z3 runs can choose different points and therefore another harness.
        let evaluator = Evaluator::new(&spec, &model)?;
        let mut args = vec![];
        for (i, result) in comparison.results.iter_mut().enumerate() {
            let claim = &nested["results"][i];
            result.outcome = match claim["outcome"].as_str() {
                Some("proven") => Outcome::Proven,
                Some("refuted") => Outcome::Refuted,
                _ => return Err("inconclusive model result".into()),
            };
            for (index, purpose) in ["feasibility", "violation"].into_iter().enumerate() {
                if index == 1 && result.outcome == Outcome::Proven {
                    continue;
                }
                let assignment: Vec<String> =
                    serde_json::from_value(claim["queries"][index]["assignment"].clone())
                        .map_err(|e| e.to_string())?;
                let sample = Sample::new(&evaluator, &result.id, purpose, &assignment)?;
                args.push(sample.args);
                comparison.replays.push(Replay {
                    id: sample.id,
                    purpose,
                    inputs: sample.inputs,
                    expected: sample.expected,
                    observed: sample.expected,
                });
            }
        }
        comparison.model = Some(model);
        let mut comparison = comparison.finish();
        let build = saved.get_mut("compiler").ok_or("missing compiler")?.take();
        // All fields other than the checked model report and the build record
        // must now match exactly, including the source-level decision.
        if saved != json!(comparison) || build["flags"] != json!(compiler::FLAGS) {
            return Err("source verdict, observations, fields or flags differ".into());
        }
        self.integrity = "not_checked";
        let (fresh, observed) = compiler::observe(&base, &candidate, &args)
            .await
            .inspect_err(|_| self.exit_code = 3)?;
        self.compiled_replays = observed.len();
        if build != json!(fresh) {
            self.integrity = "failed";
            return Err("compiler identity or harness differs".into());
        }
        self.integrity = "passed";
        if !observed
            .iter()
            .copied()
            .eq(comparison.replays.iter().map(|r| r.expected))
        {
            self.compiler_agreement = "failed";
            self.exit_code = 3;
            return Err("fresh compiled outputs contradict the model".into());
        }
        self.compiler_agreement = "passed";
        comparison.compiler = Some(fresh);
        Ok(comparison)
    }
}
