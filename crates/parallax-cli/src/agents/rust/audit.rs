//! Rebuild a completed Rust advice diagnostic without contacting a provider.
use anyhow::Result;
use parallax_agents::rust_advice;
use parallax_engine::verify::evidence::parse_document;
use parallax_rust::{
    inspect::inspect_with_spans,
    repair::audit::{audit, Attempt},
    SourceAudit,
};
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use super::{edit, AdviseRust};
use crate::{read, MAX_BYTES};

#[derive(Serialize)]
struct Audit {
    version: u32,
    target: &'static str,
    report_sha256: String,
    advice_sha256: String,
    release_authority: bool,
    exit_code: u8,
    saved_exit_code: Option<u8>,
    original: Option<SourceAudit>,
    replacement: Option<SourceAudit>,
    witnesses_replayed: usize,
    diagnostic: Option<String>,
}

pub(super) async fn run(
    args: &AdviseRust,
    report: &std::path::Path,
    recording: &std::path::Path,
) -> Result<u8> {
    let ((spec, base, candidate), saved, advice) = tokio::try_join!(
        args.pair.read(),
        read(report, 16 * MAX_BYTES),
        read(recording, 65536)
    )?;
    let mut result = Audit {
        version: 1,
        target: "rust_advice_replay",
        report_sha256: format!("{:x}", Sha256::digest(&saved)),
        advice_sha256: format!("{:x}", Sha256::digest(&advice)),
        release_authority: false,
        exit_code: 2,
        saved_exit_code: None,
        original: None,
        replacement: None,
        witnesses_replayed: 0,
        diagnostic: None,
    };
    match result
        .check(args, &saved, &advice, &spec, &base, &candidate)
        .await
    {
        Ok(()) => result.exit_code = 0,
        Err(reason) => result.diagnostic = Some(reason),
    }
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(result.exit_code)
}

impl Audit {
    async fn check(
        &mut self,
        args: &AdviseRust,
        bytes: &[u8],
        response: &[u8],
        spec: &[u8],
        base: &[u8],
        candidate: &[u8],
    ) -> Result<(), String> {
        let mut saved = parse_document(bytes).map_err(|_| "invalid Rust advice report")?;
        if saved["target"] != "rust_advice" || saved["version"] != 1 {
            return Err("expected Rust advice v1".into());
        }
        self.saved_exit_code = saved["exit_code"].as_u64().and_then(|n| n.try_into().ok());
        let advice =
            rust_advice::parse(response).map_err(|_| "invalid independent Rust suggestion")?;
        let inspection = inspect_with_spans(spec, candidate)?;
        // Never accept byte offsets or replacement text from the saved report.
        let (patch, edited) = edit(
            candidate,
            &inspection.inspection.thresholds,
            advice.threshold_index,
            &advice.operator,
        )
        .map_err(|e| e.to_string())?;
        let original = saved.get_mut("original").ok_or("missing original")?.take();
        let replacement = saved
            .get_mut("replacement")
            .ok_or("missing replacement")?
            .take();
        let witnesses = saved
            .get_mut("witnesses")
            .ok_or("missing witnesses")?
            .take();
        let code = replacement["exit_code"]
            .as_u64()
            .filter(|n| *n <= 2)
            .ok_or("expected a complete replacement")?;
        let provider = saved["provider"]
            .as_str()
            .filter(|s| matches!(*s, "recorded" | "session" | "codex"))
            .ok_or("unsupported advice provider")?;
        let expected = json!({
            "version":1,"target":"rust_advice","provider":provider,"release_authority":false,
            "id":args.id,"exit_code":code,"diagnostic":(code==2).then_some("required claims still need approval"),
            "original":null,"advice":advice,"edit":patch,"replacement":null,"witnesses":null,
        });
        if saved != expected
            || original["report"]["solver_version"] != replacement["report"]["solver_version"]
        {
            return Err("advice, edit, settings or reported outcome differ".into());
        }
        // The source audit below must also reconstruct this finding before any
        // result receives credit. A renamed ID cannot select a different target.
        if !original["results"].as_array().is_some_and(|rows| {
            rows.iter().any(|r| {
                r["id"] == args.id
                    && r["required"] == true
                    && r["approved"] == true
                    && r["outcome"] == "refuted"
            })
        }) {
            return Err("missing approved required target violation".into());
        }
        let old = serde_json::to_vec(&original).map_err(|e| e.to_string())?;
        let new = serde_json::to_vec(&replacement).map_err(|e| e.to_string())?;
        let checked = audit(
            spec,
            base,
            Attempt {
                candidate,
                report: &old,
            },
            Attempt {
                candidate: &edited,
                report: &new,
            },
            args.timeout_ms,
        )
        .await;
        self.original = Some(checked.original);
        self.replacement = checked.replacement;
        if checked.exit_code != 0 {
            self.exit_code = checked.exit_code;
            return Err(checked
                .diagnostic
                .unwrap_or_else(|| "repair evidence did not replay".into()));
        }
        self.witnesses_replayed = checked.witnesses.len();
        if witnesses != json!(checked.witnesses) {
            return Err("compiled repair witnesses differ".into());
        }
        Ok(())
    }
}
