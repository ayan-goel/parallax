//! Reconstruct the original induction problem before replaying its proof.
use crate::verify::evidence;
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};

#[derive(Debug, Serialize)]
pub struct Audit {
    pub version: u32,
    pub target: &'static str,
    pub report_sha256: String,
    pub release_authority: bool,
    pub exit_code: u8,
    pub inputs_match: bool,
    pub saved_decision: Option<String>,
    pub diagnostic: Option<String>,
    pub model_audit: Option<evidence::Audit>,
}

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Recreate the two obligations from the supplied inputs. Successful replay of
/// a refutation confirms the failed check without asserting reachability.
pub async fn audit(
    report: &[u8],
    spec: &[u8],
    model: &[u8],
    system: &[u8],
    timeout_ms: u64,
) -> Audit {
    let mut result = Audit {
        version: 1,
        target: "state_evidence_replay",
        report_sha256: hash(report),
        release_authority: false,
        exit_code: 2,
        inputs_match: false,
        saved_decision: None,
        diagnostic: None,
        model_audit: None,
    };
    match result.reconstruct(report, spec, model, system) {
        Err(reason) => result.diagnostic = Some(reason),
        Ok((nested, expanded)) => {
            let system_digest = hash(system);
            let check = evidence::audit_scoped(
                &nested,
                &expanded,
                model,
                timeout_ms,
                Some(&system_digest),
                &mut |_| {},
            )
            .await;
            result.exit_code = check.exit_code;
            result.saved_decision = check
                .saved_decision
                .clone()
                .filter(|s| matches!(s.as_str(), "pass" | "fail" | "incomplete" | "error"));
            result.diagnostic.clone_from(&check.diagnostic);
            result.model_audit = Some(check);
        }
    }
    result
}

impl Audit {
    fn reconstruct(
        &mut self,
        report: &[u8],
        spec: &[u8],
        model: &[u8],
        system: &[u8],
    ) -> Result<(Vec<u8>, Vec<u8>), String> {
        if [spec, model, system]
            .iter()
            .any(|bytes| bytes.len() > 1024 * 1024)
        {
            return Err("induction input exceeds 1 MiB".into());
        }
        let mut saved = evidence::parse_document(report)?;
        let nested = saved
            .as_object_mut()
            .and_then(|obj| obj.remove("report"))
            .ok_or("missing induction report")?;
        let spec_digest = hash(spec);
        let system_digest = hash(system);
        self.inputs_match = saved["original_spec_sha256"] == spec_digest
            && saved["system_sha256"] == system_digest
            && nested["model_sha256"] == hash(model);
        if !self.inputs_match {
            return Err("induction input digest mismatch".into());
        }
        let (description, expanded) = super::expand(spec, system)?;
        // V2 stores isolated proofs. A v1 wrapper cannot relabel them as a
        // fresh run, even if the resulting decisions would match.
        let version = match nested["version"].as_u64() {
            Some(v @ (1 | 2)) => v,
            _ => return Err("unknown induction report version".into()),
        };
        let expected = json!({
            "version": version,
            "target": "state_invariant",
            "exit_code": nested["exit_code"],
            "original_spec_sha256": spec_digest,
            "system_sha256": system_digest,
            "system": description,
        });
        if saved != expected {
            return Err("invalid induction wrapper or nested report version".into());
        }
        Ok((
            serde_json::to_vec(&nested).map_err(|e| e.to_string())?,
            expanded,
        ))
    }
}
