//! Reconstruct source, policy and model before replaying either tool.
use super::{digest, Pair};
use parallax_engine::verify::evidence;
use serde::Serialize;
use serde_json::json;

#[derive(Serialize)]
pub struct Audit {
    version: u32,
    target: &'static str,
    release_authority: bool,
    report_sha256: String,
    verification: Option<evidence::Audit>,
    compiled_replays: usize,
    saved_exit_code: Option<u8>,
    diagnostic: Option<String>,
    pub exit_code: u8,
}

/// The saved decision is returned separately. Exit zero means the original
/// outcome was reproduced, including when the proposed change was refuted.
pub async fn audit(
    saved: &[u8],
    spec: &[u8],
    base: &[u8],
    candidate: &[u8],
    timeout: u64,
) -> Audit {
    audit_with_trait(saved, spec, base, candidate, None, timeout).await
}

/// Reparse the exact original trait file before accepting external evidence.
pub async fn audit_with_trait(
    saved: &[u8],
    spec: &[u8],
    base: &[u8],
    candidate: &[u8],
    trait_file: Option<&[u8]>,
    timeout: u64,
) -> Audit {
    let mut record = Audit {
        version: 1,
        target: "fallible_rust_replay",
        release_authority: false,
        report_sha256: digest(saved),
        verification: None,
        compiled_replays: 0,
        saved_exit_code: None,
        diagnostic: None,
        exit_code: 2,
    };
    match record
        .run(saved, spec, base, candidate, trait_file, timeout)
        .await
    {
        Ok(code) => {
            record.saved_exit_code = Some(code);
            record.exit_code = 0;
        }
        Err(e) => record.diagnostic = Some(e),
    }
    record
}

impl Audit {
    async fn run(
        &mut self,
        saved: &[u8],
        spec: &[u8],
        base: &[u8],
        candidate: &[u8],
        trait_file: Option<&[u8]>,
        timeout: u64,
    ) -> Result<u8, String> {
        let pair = Pair::load(spec, base, candidate, trait_file)?;
        let mut doc = evidence::parse_document(saved)?;
        let envelope = doc.as_object_mut().ok_or("invalid report")?;
        let nested = envelope
            .remove("verification")
            .ok_or("missing verification")?;
        let compiler = envelope.remove("compiler").ok_or("missing compiler")?;
        let samples = envelope.remove("samples").ok_or("missing samples")?;
        let code = match nested["exit_code"].as_u64() {
            Some(n @ (0 | 1)) if nested["version"] == 1 => n as u8,
            _ => return Err("expected conclusive fresh model evidence".into()),
        };
        let mut expected = json!(pair.context());
        expected["exit_code"] = code.into();
        expected["diagnostic"] = serde_json::Value::Null;
        if doc != expected || compiler["flags"] != json!(crate::compiler::FLAGS) {
            return Err("source context, decision or compiler flags differ".into());
        }
        let model = serde_json::to_vec(&pair.model).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec(&nested).map_err(|e| e.to_string())?;
        let mut points = vec![];
        let checked = evidence::audit_observing(&bytes, spec, &model, timeout, &mut |p| {
            points.push(p.to_vec())
        })
        .await;
        let status = checked.exit_code;
        self.verification = Some(checked);
        if status != 0 {
            self.exit_code = status;
            return Err("solver evidence did not replay".into());
        }

        // The engine reports all saved assignments in order before the
        // freshly chosen ones. Bind the original harness to just that prefix.
        let count = nested["results"]
            .as_array()
            .ok_or("missing results")?
            .iter()
            .flat_map(|r| r["queries"].as_array().into_iter().flatten())
            .filter(|q| q["assignment"].is_array())
            .count();
        if count == 0 || count > points.len() {
            return Err("missing native samples".into());
        }
        let mut original = pair.expected(&points[..count])?;
        for row in &mut original {
            row.observed = Some(row.expected);
        }
        if samples != json!(original) {
            return Err("saved compiled observations differ".into());
        }
        let build = pair
            .compile(&mut original)
            .await
            .inspect_err(|_| self.exit_code = 3)?;
        if compiler != json!(build) {
            return Err("compiler or harness differs".into());
        }
        self.compiled_replays = count;
        // A new valid SAT assignment can exercise a different return arm.
        // Compile every new point as well without changing the saved digest.
        let mut extra = pair.expected(&points[count..])?;
        extra.retain(|point| !original.iter().any(|s| s.inputs == point.inputs));
        if !extra.is_empty() {
            let fresh = pair
                .compile(&mut extra)
                .await
                .inspect_err(|_| self.exit_code = 3)?;
            if build.build.version != fresh.build.version {
                return Err("compiler changed during replay".into());
            }
            self.compiled_replays += extra.len();
        }
        Ok(code)
    }
}
