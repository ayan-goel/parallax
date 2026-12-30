//! A retained state policy must cover the exact bytes sent to induction.
use crate::{read, Format, MAX_BYTES};
use anyhow::Result;
use parallax_engine::{
    system::{
        self,
        review::{Pair, Review},
        Induction,
    },
    verify::evidence::parse_document,
};
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::path::Path;

pub(crate) async fn prepare(
    old_spec: &Path,
    old_system: &Path,
    spec: &[u8],
    system: &[u8],
) -> Result<Option<Pair>> {
    let (before, definition) =
        tokio::try_join!(read(old_spec, MAX_BYTES), read(old_system, MAX_BYTES))?;
    match Pair::new(&before, &definition, spec, system) {
        Ok(pair) => Ok(Some(pair)),
        Err(reason) => {
            eprintln!("parallax: {reason}");
            Ok(None)
        }
    }
}

#[derive(Serialize)]
struct Checked<'a> {
    target: &'static str,
    version: u32,
    exit_code: u8,
    review: &'a Review,
    verification: Option<&'a Induction>,
}

pub(super) fn print(
    review: &Review,
    verification: Option<&Induction>,
    format: Format,
) -> Result<()> {
    let exit_code = verification.map_or(review.exit_code, |v| v.exit_code);
    match format {
        Format::Json => println!(
            "{}",
            serde_json::to_string_pretty(&Checked {
                target: "reviewed_state",
                version: 1,
                exit_code,
                review,
                verification
            })?
        ),
        Format::Text => crate::review::state_summary(review)?,
    }
    Ok(())
}

#[derive(Serialize)]
struct Audit {
    version: u32,
    target: &'static str,
    report_sha256: String,
    release_authority: bool,
    exit_code: u8,
    saved_decision: Option<String>,
    baseline_matches: bool,
    verification: Option<system::evidence::Audit>,
    diagnostic: Option<String>,
}

pub(crate) async fn replay(
    pair: Pair,
    saved: &[u8],
    spec: &[u8],
    model: &[u8],
    system: &[u8],
    timeout: u64,
    format: Format,
) -> Result<u8> {
    let mut result = Audit {
        version: 1,
        target: "reviewed_state_replay",
        report_sha256: format!("{:x}", Sha256::digest(saved)),
        release_authority: false,
        exit_code: 2,
        saved_decision: None,
        baseline_matches: false,
        verification: None,
        diagnostic: None,
    };
    match reconstruct(pair, saved, timeout).await {
        Err(reason) => result.diagnostic = Some(reason),
        Ok(bytes) => {
            result.baseline_matches = true;
            let verification = system::evidence::audit(&bytes, spec, model, system, timeout).await;
            result.exit_code = verification.exit_code;
            if verification.exit_code == 0 {
                result
                    .saved_decision
                    .clone_from(&verification.saved_decision);
            } else {
                result.diagnostic.clone_from(&verification.diagnostic);
            }
            result.verification = Some(verification);
        }
    }
    match format {
        Format::Json => println!("{}", serde_json::to_string_pretty(&result)?),
        Format::Text => {
            println!(
                "Reviewed state replay · exit {} · no release authority",
                result.exit_code
            );
            println!("Baseline matches  {}", result.baseline_matches);
            if let Some(decision) = result.saved_decision {
                println!("Saved decision  {decision}");
            }
            if let Some(reason) = result.diagnostic {
                println!("  {reason}");
            }
        }
    }
    Ok(result.exit_code)
}

async fn reconstruct(pair: Pair, saved: &[u8], timeout: u64) -> Result<Vec<u8>, String> {
    let mut doc = parse_document(saved)?;
    let nested = doc
        .get_mut("verification")
        .ok_or("missing induction check")?
        .take();
    if doc["review"]["approval_retained"] != true || nested.is_null() {
        return Err("no retained review and completed induction".into());
    }
    // A retained review is structural and deterministic. Replaying a forged
    // approval must not cause execution of a disputed semantic query.
    let bytes = serde_json::to_vec(&doc.get_mut("review").ok_or("missing review")?.take())
        .map_err(|e| e.to_string())?;
    let checked = pair.audit(&bytes, timeout).await;
    if checked.exit_code != 0 || checked.saved_exit_code != Some(0) {
        return Err("trusted state policy did not retain approval".into());
    }
    let expected = json!({"version":1,"target":"reviewed_state","exit_code":nested["exit_code"],
        "review":null,"verification":null});
    if doc != expected {
        return Err("state review or verification wrapper differs".into());
    }
    serde_json::to_vec(&nested).map_err(|e| e.to_string())
}
