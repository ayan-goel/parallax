//! Reconstruct review gates from caller-supplied bytes before replaying
//! verification. A rejected or incomplete review cannot produce proof evidence.
use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use parallax_engine::{approval, review, verify::evidence};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{header, ReplayEvidence};
use crate::{read, signature::Signed, Format, MAX_BYTES};

#[derive(Args)]
pub(super) struct Options {
    /// Reconstruct a retained baseline review before model or source replay.
    #[arg(long, requires = "spec", conflicts_with = "composition")]
    pub(super) baseline_spec: Option<PathBuf>,
    /// Require the original independent review record for this model.
    #[arg(long, requires = "model", conflicts_with_all = ["base", "candidate", "composition"])]
    approval_record: Option<PathBuf>,
    /// Current protected policy. Requires the original signature.
    #[arg(long, requires_all = ["approval_record", "approval_signature"], conflicts_with_all = ["base", "candidate", "composition"])]
    approval_policy: Option<PathBuf>,
    /// Detached Ed25519 reviewer signature for the original record.
    #[arg(long, requires_all = ["approval_record", "approval_policy"], conflicts_with_all = ["base", "candidate", "composition"])]
    approval_signature: Option<PathBuf>,
}

impl Options {
    pub fn requested(&self) -> bool {
        self.baseline_spec.is_some() || self.approval_record.is_some()
    }
}

enum Subject {
    Source(Vec<u8>, Vec<u8>),
    Model(Vec<u8>),
}

struct Inputs {
    baseline: Option<Vec<u8>>,
    record: Option<Vec<u8>>,
    signed: Option<Signed>,
    subject: Subject,
}

impl Inputs {
    async fn read(args: &ReplayEvidence) -> Result<Self> {
        let opts = &args.review;
        let baseline = if let Some(p) = &opts.baseline_spec {
            Some(read(p, MAX_BYTES).await?)
        } else {
            None
        };
        let record = if let Some(p) = &opts.approval_record {
            Some(read(p, MAX_BYTES).await?)
        } else {
            None
        };
        let signed = match (&opts.approval_policy, &opts.approval_signature) {
            (Some(p), Some(s)) => Some(Signed::load(p, s).await?),
            (None, None) => None,
            _ => anyhow::bail!("incomplete signature options"),
        };
        let subject = match (&args.model, &args.base, &args.candidate) {
            (Some(m), None, None) => Subject::Model(read(m, MAX_BYTES).await?),
            (None, Some(a), Some(b)) => {
                Subject::Source(read(a, MAX_BYTES).await?, read(b, MAX_BYTES).await?)
            }
            _ => anyhow::bail!("expected model or Rust pair"),
        };
        Ok(Self {
            baseline,
            record,
            signed,
            subject,
        })
    }
}

#[derive(Serialize)]
struct Audit {
    version: u32,
    target: &'static str,
    report_sha256: String,
    saved_decision: Option<String>,
    release_authority: bool,
    exit_code: u8,
    diagnostic: Option<String>,
    approval_matches: Option<bool>,
    authorization_matches: Option<bool>,
    baseline_matches: Option<bool>,
    verification: Option<Value>,
}

pub(super) async fn run(args: &ReplayEvidence, raw: &[u8], spec: &[u8]) -> Result<u8> {
    let inputs = Inputs::read(args).await?;
    let mut audit = Audit {
        version: 1,
        target: "reviewed_evidence_replay",
        report_sha256: format!("{:x}", Sha256::digest(raw)),
        saved_decision: None,
        release_authority: false,
        exit_code: 2,
        diagnostic: None,
        approval_matches: None,
        authorization_matches: None,
        baseline_matches: None,
        verification: None,
    };
    if let Err(e) = audit.check(inputs, raw, spec, args.timeout_ms).await {
        audit.diagnostic = Some(e);
    }
    match args.format {
        Format::Json => println!("{}", serde_json::to_string_pretty(&audit)?),
        Format::Text => {
            header(audit.exit_code, audit.saved_decision.as_deref());
            for (label, matched) in [
                ("Approval record", audit.approval_matches),
                ("Signature and policy", audit.authorization_matches),
                ("Baseline review", audit.baseline_matches),
            ] {
                if let Some(value) = matched {
                    println!("{label} matches  {value}");
                }
            }
            if let Some(e) = &audit.diagnostic {
                println!("{e}");
            }
        }
    }
    Ok(audit.exit_code)
}

impl Audit {
    async fn check(
        &mut self,
        inputs: Inputs,
        raw: &[u8],
        spec: &[u8],
        timeout: u64,
    ) -> Result<(), String> {
        let mut saved = evidence::parse_document(raw)?;
        let mut envelope =
            json!({"version":1,"target":"reviewed_model","verification":null,"review":null});
        if let (Some(record), Subject::Model(model)) = (&inputs.record, &inputs.subject) {
            self.approval_matches = Some(false);
            let receipt = approval::check(spec, model, record)?;
            if saved["approval"] != json!(receipt) {
                return Err("approval receipt mismatch".into());
            }
            self.approval_matches = Some(true);
            if let Some(signed) = &inputs.signed {
                self.authorization_matches = Some(false);
                let time = saved["authorization"]["checked_at"]
                    .as_u64()
                    .ok_or("missing approval check time")?;
                let auth = signed.replay(&receipt, time)?;
                if saved["authorization"] != json!(auth) {
                    return Err("reviewer authorization mismatch".into());
                }
                self.authorization_matches = Some(true);
                envelope["target"] = "signed_model".into();
                envelope["authorization"] = json!(auth);
            } else {
                envelope["target"] = "approved_model".into();
            }
            envelope["approval"] = json!(receipt);
        }
        if let Some(baseline) = inputs.baseline {
            self.baseline_matches = Some(false);
            let fresh = review::compare(&baseline, spec, timeout).await?;
            if fresh.exit_code != 0 {
                self.exit_code = fresh.exit_code;
                return Err("baseline did not retain approval".into());
            }
            // Approval retention excludes changed claims and every symbolic
            // review query. Reconstruct the complete deterministic report.
            if saved["review"] != json!(fresh) {
                return Err("baseline review mismatch".into());
            }
            self.baseline_matches = Some(true);
            envelope["review"] = json!(fresh);
        }
        let (code, decision, verification) = match inputs.subject {
            Subject::Source(base, candidate) => {
                saved
                    .as_object_mut()
                    .ok_or("expected reviewed comparison")?
                    .remove("review");
                let result =
                    parallax_rust::audit_source(&encode(&saved)?, spec, &base, &candidate, timeout)
                        .await;
                (
                    result.exit_code,
                    result.saved_decision.clone(),
                    json!(result),
                )
            }
            Subject::Model(model) => {
                let nested = saved
                    .get_mut("verification")
                    .ok_or("missing verification")?
                    .take();
                if !nested.is_object() {
                    return Err("verification did not run".into());
                }
                envelope["exit_code"] = nested["exit_code"].clone();
                if saved != envelope {
                    return Err("model review wrapper mismatch".into());
                }
                let result = evidence::audit(&encode(&nested)?, spec, &model, timeout).await;
                (
                    result.exit_code,
                    result.saved_decision.clone(),
                    json!(result),
                )
            }
        };
        self.exit_code = code;
        self.saved_decision =
            decision.filter(|d| matches!(d.as_str(), "pass" | "fail" | "incomplete" | "error"));
        self.verification = Some(verification);
        if code != 0 {
            return Err("nested verification did not replay".into());
        }
        Ok(())
    }
}

fn encode(v: &Value) -> Result<Vec<u8>, String> {
    serde_json::to_vec(v).map_err(|e| e.to_string())
}
