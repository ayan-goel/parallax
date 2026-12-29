//! Bind a separately trusted, independent review to a model and manifest.
//!
//! The caller must protect the record and establish who supplied it. Matching
//! content digests cannot authenticate a reviewer or detect identity aliases.
//! This module makes no proof, release or authorization decision.

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    compile::compile,
    ir::{Model, Specification},
};

#[derive(Debug, Serialize)]
pub struct Identity {
    pub version: u32,
    pub target: &'static str,
    pub release_authority: bool,
    pub spec_sha256: String,
    pub source_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    version: u32,
    reviewer: String,
    author: String,
    rationale: String,
    spec_sha256: String,
    source_sha256: String,
}

#[derive(Debug, Serialize)]
pub struct Receipt {
    pub version: u32,
    pub target: &'static str,
    pub release_authority: bool,
    pub spec_sha256: String,
    pub source_sha256: String,
    pub record_sha256: String,
    pub reviewer: String,
    pub author: String,
    pub rationale: String,
    pub requirements: Vec<Revision>,
}

#[derive(Debug, Serialize)]
pub struct Revision {
    pub id: String,
    pub revision: u32,
    pub required: bool,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn parse<T: DeserializeOwned>(bytes: &[u8], label: &str) -> Result<T, String> {
    if bytes.len() > 1024 * 1024 {
        return Err(format!("{label} exceeds 1 MiB"));
    }
    // Serde's struct deserializer also accepts positional arrays. Approval
    // records require explicit names for both roles and both content digests.
    if bytes.trim_ascii_start().first() != Some(&b'{') {
        return Err(format!("expected a JSON object for {label}"));
    }
    serde_json::from_slice(bytes).map_err(|e| format!("invalid {label}: {e}"))
}

fn inputs(spec: &[u8], source: &[u8]) -> Result<(Identity, Specification), String> {
    let manifest: Specification = parse(spec, "specification")?;
    let model: Model = parse(source, "model")?;
    if manifest.requirements.is_empty() {
        return Err("review requires at least one claim".into());
    }
    compile(&manifest, &model)?;
    let identity = Identity {
        version: 1,
        target: "approval_identity",
        release_authority: false,
        spec_sha256: digest(spec),
        source_sha256: digest(source),
    };
    Ok((identity, manifest))
}

/// Identify the exact bytes of a well-typed manifest and model, including
/// drafts. Changing approval flags changes the manifest digest as well.
pub fn identity(spec: &[u8], source: &[u8]) -> Result<Identity, String> {
    inputs(spec, source).map(|(identity, _)| identity)
}

fn handle(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if !name.bytes().any(|b| b.is_ascii_alphanumeric())
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-@:/+".contains(&b))
    {
        return Err("expected a nonblank ASCII identity handle".into());
    }
    Ok(name.to_ascii_lowercase())
}

/// Check a trusted version 1 review record against the exact reviewed files.
/// Every claim, including each advisory claim, must already carry approval.
/// No record can promote a draft or override a failed verification.
pub fn check(spec: &[u8], source: &[u8], record: &[u8]) -> Result<Receipt, String> {
    let review: Record = parse(record, "approval record")?;
    if review.version != 1 {
        return Err("expected approval record version 1".into());
    }
    let reviewer = handle(&review.reviewer)?;
    let author = handle(&review.author)?;
    if reviewer == author {
        return Err("the author cannot serve as independent reviewer".into());
    }
    if review.rationale.trim().is_empty() {
        return Err("expected a review rationale".into());
    }
    let (identity, manifest) = inputs(spec, source)?;
    if identity.spec_sha256 != review.spec_sha256 {
        return Err("specification digest differs from the reviewed content".into());
    }
    if identity.source_sha256 != review.source_sha256 {
        return Err("model digest differs from the reviewed content".into());
    }
    let mut requirements = Vec::new();
    for claim in manifest.requirements {
        if !claim.approved {
            return Err(format!("{} is still a draft", claim.id));
        }
        requirements.push(Revision {
            id: claim.id,
            revision: claim.revision,
            required: claim.required,
        });
    }
    Ok(Receipt {
        version: 1,
        target: "approval_receipt",
        release_authority: false,
        spec_sha256: identity.spec_sha256,
        source_sha256: identity.source_sha256,
        record_sha256: digest(record),
        reviewer,
        author,
        rationale: review.rationale,
        requirements,
    })
}

#[cfg(test)]
mod tests;
