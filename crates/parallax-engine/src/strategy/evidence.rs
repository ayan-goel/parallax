//! Rebuild strategy obligations from caller-selected inputs. Never accept
//! a saved plan, edit location or diagnosis as an instruction to execute.
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{
    assessment::{Assessment, ResultRow},
    limits,
    probe::Probe,
    repair, split,
};
use crate::{
    eval::evaluate,
    ir::{Model, Specification},
    policy::{Decision, Outcome},
    verify::evidence::{self, parse_document},
};

/// The caller chooses which second check was intended, independently of the report.
pub enum Proposal<'a> {
    Split(&'a [u8]),
    Repair(&'a [u8]),
}

#[derive(Serialize)]
pub struct Audit {
    pub version: u32,
    pub target: &'static str,
    pub release_authority: bool,
    pub report_sha256: String,
    pub proposal_sha256: String,
    pub saved_exit_code: Option<u8>,
    pub exit_code: u8,
    pub original: Option<evidence::Audit>,
    pub follow_up: Option<evidence::Audit>,
    pub diagnostic: Option<String>,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Replay both fresh model reports, including any saved refutations. A
/// consistent strategy failure still has audit exit 0 and no release authority.
pub async fn audit(
    report: &[u8],
    spec: &[u8],
    model: &[u8],
    proposal: Proposal<'_>,
    timeout_ms: u64,
) -> Audit {
    let bytes = match proposal {
        Proposal::Split(p) | Proposal::Repair(p) => p,
    };
    let mut result = Audit {
        version: 1,
        target: "strategy_replay",
        release_authority: false,
        report_sha256: digest(report),
        proposal_sha256: digest(bytes),
        saved_exit_code: None,
        exit_code: 2,
        original: None,
        follow_up: None,
        diagnostic: None,
    };
    if let Err(reason) = limits([spec, model, bytes]) {
        result.diagnostic = Some(reason);
        return result;
    }
    match result.run(report, spec, model, proposal, timeout_ms).await {
        Ok(()) => result.exit_code = 0,
        Err(reason) => result.diagnostic = Some(reason),
    }
    result
}

impl Audit {
    async fn stage(
        &mut self,
        doc: &Value,
        spec: &[u8],
        model: &[u8],
        timeout: u64,
        observe: &mut evidence::Observer<'_>,
    ) -> Result<Assessment, String> {
        if doc["version"] != 1 {
            return Err("strategy checks require fresh model v1 evidence".into());
        }
        let bytes = serde_json::to_vec(doc).map_err(|e| e.to_string())?;
        let check = evidence::audit_scoped(&bytes, spec, model, timeout, None, observe).await;
        let code = check.exit_code;
        if self.original.is_none() {
            self.original = Some(check);
        } else {
            self.follow_up = Some(check);
        }
        if code != 0 {
            self.exit_code = code;
            return Err("strategy model evidence did not replay".into());
        }
        // Read only this compact projection after the engine has reconstructed
        // every requirement, assignment, query and the complete decision.
        let results = doc["results"]
            .as_array()
            .ok_or("missing results")?
            .iter()
            .map(|r| {
                Ok(ResultRow {
                    id: r["id"].as_str().ok_or("missing ID")?.to_owned(),
                    approved: r["approved"].as_bool().ok_or("missing approval")?,
                    outcome: match r["outcome"].as_str() {
                        Some("proven") => Outcome::Proven,
                        Some("refuted") => Outcome::Refuted,
                        _ => return Err("inconclusive strategy evidence"),
                    },
                })
            })
            .collect::<Result<Vec<_>, &str>>()?;
        Ok(Assessment {
            decision: match doc["decision"].as_str() {
                Some("pass") => Decision::Pass,
                Some("fail") => Decision::Fail,
                Some("incomplete") => Decision::Incomplete,
                _ => return Err("invalid decision".into()),
            },
            model_sha256: digest(model),
            results,
        })
    }

    async fn run(
        &mut self,
        bytes: &[u8],
        spec: &[u8],
        model: &[u8],
        proposal: Proposal<'_>,
        timeout: u64,
    ) -> Result<(), String> {
        let mut saved = parse_document(bytes)?;
        let (target, stage) = match proposal {
            Proposal::Split(_) => ("case_split", "obligations"),
            Proposal::Repair(_) => ("model_repair", "replacement"),
        };
        if saved["target"] != target || saved["version"] != 1 || saved["release_authority"] != false
        {
            return Err("expected a v1 strategy diagnostic".into());
        }
        self.saved_exit_code = saved["exit_code"].as_u64().and_then(|c| c.try_into().ok());
        let original = saved.get_mut("original").ok_or("missing original")?.take();
        let follow = saved.get_mut(stage).ok_or("missing follow-up")?.take();
        if original["solver_version"] != follow["solver_version"] {
            return Err("solver changed between attempts".into());
        }
        let mut expected = json!({"version":1,"target":target,"release_authority":false,"original":null,(stage):null});
        let (code, diagnostic) = match proposal {
            Proposal::Split(plan) => {
                let plan: split::Plan =
                    serde_json::from_slice(plan).map_err(|_| "invalid split plan")?;
                let expanded = plan.expand(spec)?;
                let mut original_probe = Probe::new(spec, model)?;
                let mut case_probe = Probe::new(&expanded, model)?;
                let before = self
                    .stage(&original, spec, model, timeout, &mut |v| {
                        case_probe.observe(v)
                    })
                    .await?;
                let after = self
                    .stage(&follow, &expanded, model, timeout, &mut |v| {
                        original_probe.observe(v)
                    })
                    .await?;
                expected["id"] = json!(plan.id);
                expected["plan_sha256"] = json!(self.proposal_sha256);
                split::classify(
                    &before,
                    &after,
                    &plan.id,
                    Some(&original_probe),
                    Some(&case_probe),
                )
            }
            Proposal::Repair(replacement) => {
                let mut original_probe = Probe::new(spec, model)?;
                let mut replacement_probe = Probe::new(spec, replacement)?;
                let before = self
                    .stage(&original, spec, model, timeout, &mut |v| {
                        replacement_probe.observe(v)
                    })
                    .await?;
                let after = self
                    .stage(&follow, spec, replacement, timeout, &mut |v| {
                        original_probe.observe(v)
                    })
                    .await?;
                let old: Model = serde_json::from_slice(model).map_err(|e| e.to_string())?;
                let new: Model = serde_json::from_slice(replacement).map_err(|e| e.to_string())?;
                let (binding, location) = repair::edit(&old, &new).unzip();
                let replay = diagnoses(spec, &original, &old, &new)?;
                expected["binding"] = json!(binding);
                expected["location"] = json!(location);
                expected["diagnoses"] = json!(replay.diagnoses);
                repair::classify(
                    &before,
                    &after,
                    &replay,
                    binding.is_some(),
                    Some(&original_probe),
                    Some(&replacement_probe),
                )
            }
        };
        if code == 3 {
            self.exit_code = 3;
            return Err("contradictory strategy evidence".into());
        }
        expected["exit_code"] = json!(code);
        expected["diagnostic"] = json!(diagnostic);
        if expected != saved {
            return Err("strategy fields, diagnoses or decision differ".into());
        }
        Ok(())
    }
}

fn diagnoses(
    spec: &[u8],
    original: &Value,
    old: &Model,
    new: &Model,
) -> Result<repair::Replay, String> {
    let manifest: Specification = serde_json::from_slice(spec).map_err(|e| e.to_string())?;
    let mut points = Vec::new();
    // A fresh solver may choose another valid assignment. Reproduce the old
    // diagnosis on the exact observations established by the first audit.
    for (index, req) in manifest.requirements.iter().enumerate() {
        let row = &original["results"][index];
        if row["outcome"] == "refuted" {
            let inputs = serde_json::from_value(row["witness"]["inputs"].clone())
                .map_err(|_| "invalid witness inputs")?;
            points.push((req, evaluate(&manifest, old, &inputs)?));
        }
    }
    repair::diagnose(
        &manifest,
        points.iter().map(|(req, point)| (*req, point)),
        old,
        Some(new),
    )
}
