//! Recompute the selected source translation before checking any saved proof.
//! Native data is supplied independently. This path never builds a crate.
use super::{digest, prepare, Prepared};
use parallax_engine::verify::evidence::{self, parse_document};
use serde::Serialize;
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Serialize)]
pub struct Audit {
    version: u32,
    target: &'static str,
    release_authority: bool,
    report_sha256: String,
    context_matches: bool,
    saved_exit_code: Option<u8>,
    verification: Option<evidence::Audit>,
    diagnostic: Option<String>,
    pub exit_code: u8,
}

/// Accept only a complete diagnostic for the supplied snapshot, contract
/// and native record. Return the original exit separately on successful replay.
pub async fn audit(
    files: BTreeMap<String, Vec<u8>>,
    contract: String,
    observations: &[u8],
    saved: &[u8],
    timeout: u64,
) -> Audit {
    let mut result = Audit {
        version: 1,
        target: "rust_module_replay",
        release_authority: false,
        report_sha256: digest(saved),
        context_matches: false,
        saved_exit_code: None,
        verification: None,
        diagnostic: None,
        exit_code: 2,
    };
    match prepare(files, contract, observations).await {
        Ok(context) => result.check(&context, saved, timeout).await,
        Err(reason) => result.diagnostic = Some(reason),
    }
    result
}

impl Audit {
    async fn check(&mut self, context: &Prepared, saved: &[u8], timeout: u64) {
        let (report, code) = match reconstruct(context, saved) {
            Ok(inputs) => inputs,
            Err(reason) => {
                self.diagnostic = Some(reason);
                return;
            }
        };
        self.context_matches = true;
        let checked = evidence::audit(
            &report,
            context.specification.as_bytes(),
            context.model.as_bytes(),
            timeout,
        )
        .await;
        self.exit_code = checked.exit_code;
        if checked.exit_code == 0 {
            self.saved_exit_code = Some(code);
        } else {
            self.diagnostic.clone_from(&checked.diagnostic);
        }
        self.verification = Some(checked);
    }
}

fn reconstruct(context: &Prepared, saved: &[u8]) -> Result<(Vec<u8>, u8), String> {
    if !context.observations_match {
        return Err("native observations differ from the reviewed translation".into());
    }
    let mut doc = parse_document(saved)?;
    let nested = doc
        .get_mut("verification")
        .ok_or("missing module proof")?
        .take();
    let code = match nested["exit_code"].as_u64() {
        Some(v @ (0 | 1)) if nested["version"] == 1 => v as u8,
        _ => return Err("expected a conclusive fresh module proof".into()),
    };
    // Rebuild every field, including file identities, source locations,
    // exact serialized inputs and the complete native observation digest.
    let mut expected = json!(context);
    expected["verification"] = serde_json::Value::Null;
    expected["exit_code"] = code.into();
    if doc != expected {
        return Err("module context or recorded decision differs".into());
    }
    Ok((
        serde_json::to_vec(&nested).map_err(|e| e.to_string())?,
        code,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> Prepared {
        Prepared {
            version: 1,
            target: "rust_module_check",
            release_authority: false,
            profile_revision: "fixture",
            contract: "test".into(),
            domain: "one sample",
            assumed_build: "test",
            source_digests: BTreeMap::from([("fixture.rs", "digest")]),
            sites: vec![],
            observations_sha256: "observed".into(),
            observations: json!({"value":"one"}),
            observations_match: true,
            specification: "spec".into(),
            model: "model".into(),
        }
    }

    #[test]
    fn require_exact_inputs_and_refuse_partial_documents() {
        let mut context = context();
        let mut doc = json!(context);
        doc["verification"] = json!({"version":1,"exit_code":1});
        doc["exit_code"] = json!(1);
        assert_eq!(
            reconstruct(&context, doc.to_string().as_bytes()).unwrap().1,
            1
        );
        for (pointer, bad) in [
            ("/contract", json!("different")),
            ("/domain", json!("larger")),
            ("/profile_revision", json!("other")),
            ("/source_digests/fixture.rs", json!("changed")),
            ("/observations_sha256", json!("altered")),
            ("/observations/value", json!("other")),
            ("/specification", json!("changed")),
            ("/model", json!("changed")),
            ("/sites", json!([{}])),
            ("/release_authority", json!(true)),
            ("/verification/version", json!(2)),
            ("/exit_code", json!(0)),
            ("/verification/exit_code", json!(2)),
        ] {
            let mut modified = doc.clone();
            *modified.pointer_mut(pointer).unwrap() = bad;
            assert!(
                reconstruct(&context, modified.to_string().as_bytes()).is_err(),
                "{pointer}"
            );
        }
        let duplicate = doc.to_string().replacen('{', "{\"version\":1,", 1);
        for bad in ["[]", "{}", "null", &duplicate] {
            assert!(reconstruct(&context, bad.as_bytes()).is_err());
        }
        context.observations_match = false;
        assert!(reconstruct(&context, doc.to_string().as_bytes()).is_err());
    }
}
