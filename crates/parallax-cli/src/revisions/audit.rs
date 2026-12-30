//! Replay the exact comparison inside a Git report and verify the binding to
//! protected local objects. No saved argument is ever executed.
use std::path::Path;

use parallax_engine::verify::evidence::parse_document;
use parallax_rust::{audit_source, SourceAudit};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::{ci, Failure, Revisions};
use crate::{read, MAX_BYTES};

#[derive(Serialize)]
pub(super) struct Audit {
    target: &'static str,
    version: u32,
    release_authority: bool,
    report_sha256: Option<String>,
    timeout_ms: u64,
    saved_decision: Option<String>,
    inputs_match: bool,
    source_audit: Option<SourceAudit>,
    ci_matches: Option<bool>,
    diagnostic: Option<String>,
    pub(super) exit_code: u8,
}

pub(super) async fn run(args: &Revisions, path: &Path) -> anyhow::Result<u8> {
    let result = match read(path, 16 * MAX_BYTES).await {
        Ok(bytes) => audit_bytes(args, &bytes).await,
        Err(_) => Audit {
            exit_code: 3,
            diagnostic: Some("cannot read Git report within 16 MiB limit".into()),
            ..initial(args)
        },
    };
    println!("{}", ci::encode(&result)?);
    Ok(result.exit_code)
}

fn initial(args: &Revisions) -> Audit {
    Audit {
        target: "git_evidence_replay",
        version: 1,
        release_authority: false,
        report_sha256: None,
        timeout_ms: args.timeout_ms,
        saved_decision: None,
        inputs_match: false,
        source_audit: None,
        ci_matches: None,
        diagnostic: None,
        exit_code: 2,
    }
}

pub(super) async fn audit_bytes(args: &Revisions, bytes: &[u8]) -> Audit {
    let mut audit = initial(args);
    match audit.check(args, bytes).await {
        Ok(()) => audit.exit_code = 0,
        Err(Failure::Input(reason)) => audit.diagnostic = Some(reason),
        Err(Failure::Tool(reason)) => {
            audit.diagnostic = Some(reason);
            audit.exit_code = 3;
        }
    }
    audit
}

fn invalid(reason: &str) -> Failure {
    Failure::Input(reason.into())
}

impl Audit {
    async fn check(&mut self, args: &Revisions, bytes: &[u8]) -> Result<(), Failure> {
        self.report_sha256 = Some(format!("{:x}", Sha256::digest(bytes)));
        let mut document = parse_document(bytes)
            .map_err(|_| invalid("invalid or duplicate-key Git report JSON"))?;
        let mut saved = if args.ci {
            if document["target"] != "git_revisions_ci" || document["version"] != 1 {
                return Err(invalid("expected git_revisions_ci v1"));
            }
            document
                .get_mut("report")
                .ok_or_else(|| invalid("missing CI report"))?
                .take()
        } else {
            document.take()
        };
        if saved["target"] != "git_revisions"
            || saved["version"] != 1
            || !saved["comparison"].is_object()
        {
            return Err(invalid("expected git_revisions v1 with a comparison"));
        }
        self.saved_decision = saved["decision"]
            .as_str()
            .filter(|s| matches!(*s, "pass" | "fail" | "incomplete" | "error"))
            .map(str::to_owned);

        // Bind commits, paths, blob IDs and file digests before solver or
        // compiler work. Only the caller can select these objects.
        let inputs = args.resolve().await?;
        let comparison = saved["comparison"].take();
        let mut expected = args.wrapper(&inputs, &comparison);
        self.inputs_match = ["base", "candidate", "spec"]
            .iter()
            .all(|&name| expected[name] == saved[name]);
        if expected != saved {
            return Err(invalid("Git identities or comparison wrapper differ"));
        }
        let nested =
            serde_json::to_vec(&comparison).map_err(|_| invalid("invalid source comparison"))?;
        let audit = audit_source(
            &nested,
            &inputs.spec.bytes,
            &inputs.before.bytes,
            &inputs.after.bytes,
            args.timeout_ms,
        )
        .await;
        let code = audit.exit_code;
        self.source_audit = Some(audit);
        match code {
            0 => (),
            3 => return Err(Failure::Tool("source evidence replay failed".into())),
            _ => return Err(invalid("source evidence did not replay")),
        }
        if args.ci {
            // Both documents now omit the verified inner report. Compare
            // every CI field, including extra or missing keys and argv order.
            expected["comparison"] = comparison;
            let mut rendered = ci::envelope(expected, None, args.timeout_ms);
            rendered["report"] = Value::Null;
            let matches = document == rendered;
            self.ci_matches = Some(matches);
            if !matches {
                return Err(invalid("CI envelope differs from audited Git comparison"));
            }
        }
        Ok(())
    }
}
