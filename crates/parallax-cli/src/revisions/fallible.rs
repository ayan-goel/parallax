//! Bind fallible source evidence to independently selected Git objects.
use super::{ci, identity, Failure, Git, Inputs, Revisions};
use crate::{read, MAX_BYTES};
use parallax_engine::verify::evidence::parse_document;
use parallax_rust::fallible;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

struct Contract {
    identity: Value,
    bytes: Vec<u8>,
}

async fn resolve(args: &Revisions, inputs: &Inputs) -> Result<Option<Contract>, Failure> {
    let Some(path) = &args.trait_file else {
        return Ok(None);
    };
    // Reuse the base already resolved for the policy. A moving ref or
    // candidate replacement cannot silently substitute a different trait.
    let blob = Git(&args.repo)
        .blob(&inputs.base, path)
        .await
        .map_err(|e| e.at("trait"))?;
    Ok(Some(Contract {
        identity: identity(&inputs.base, path, &blob),
        bytes: blob.bytes,
    }))
}

fn envelope(args: &Revisions, inputs: &Inputs, contract: Option<&Contract>, code: u8) -> Value {
    let path = args.candidate_path.as_ref().unwrap_or(&args.path);
    let mut doc = json!({
        "version":1,"target":"git_fallible_rust","release_authority":false,"exit_code":code,
        "spec":identity(&inputs.base,&args.spec,&inputs.spec),
        "base":identity(&inputs.base,&args.path,&inputs.before),
        "candidate":identity(&inputs.candidate,path,&inputs.after),
        "comparison":null
    });
    if let Some(contract) = contract {
        doc["version"] = json!(2);
        doc["trait_file"] = contract.identity.clone();
    }
    doc
}

pub(super) async fn compare(args: &Revisions) -> Result<(u8, Value), Failure> {
    let inputs = args.resolve().await?;
    let contract = resolve(args, &inputs).await?;
    let result = fallible::compare_with_trait(
        &inputs.spec.bytes,
        &inputs.before.bytes,
        &inputs.after.bytes,
        contract.as_ref().map(|c| c.bytes.as_slice()),
        args.timeout_ms,
    )
    .await
    .map_err(Failure::Input)?;
    let code = result.exit_code;
    let mut doc = envelope(args, &inputs, contract.as_ref(), code);
    doc["comparison"] = json!(result);
    Ok((code, doc))
}

async fn audit(args: &Revisions, path: &std::path::Path) -> Result<(u8, Value), Failure> {
    let bytes = read(path, 16 * MAX_BYTES)
        .await
        .map_err(|_| Failure::Tool("cannot read Git report within 16 MiB limit".into()))?;
    audit_bytes(args, &bytes).await
}

pub(super) async fn audit_bytes(args: &Revisions, bytes: &[u8]) -> Result<(u8, Value), Failure> {
    let mut saved = parse_document(bytes).map_err(Failure::Input)?;
    let nested = saved
        .get_mut("comparison")
        .ok_or_else(|| Failure::Input("missing comparison".into()))?
        .take();
    let code = match nested["exit_code"].as_u64() {
        Some(n @ (0 | 1))
            if nested["target"] == "fallible_rust"
                && matches!(nested["version"].as_u64(), Some(1..=4)) =>
        {
            n as u8
        }
        _ => {
            return Err(Failure::Input(
                "expected conclusive fallible Rust evidence".into(),
            ))
        }
    };
    // Equal file bytes do not establish which policy, commit or path was
    // selected. Verify the entire wrapper before invoking either proof tool.
    let inputs = args.resolve().await?;
    let contract = resolve(args, &inputs).await?;
    if saved != envelope(args, &inputs, contract.as_ref(), code) {
        return Err(Failure::Input(
            "Git input identities or result differ".into(),
        ));
    }
    let body = serde_json::to_vec(&nested).map_err(|e| Failure::Input(e.to_string()))?;
    let result = fallible::audit_with_trait(
        &body,
        &inputs.spec.bytes,
        &inputs.before.bytes,
        &inputs.after.bytes,
        contract.as_ref().map(|c| c.bytes.as_slice()),
        args.timeout_ms,
    )
    .await;
    Ok((
        result.exit_code,
        json!({
            "version":1,"target":"git_fallible_replay","release_authority":false,
            "report_sha256":format!("{:x}",Sha256::digest(bytes)),
            "source_audit":result,"exit_code":result.exit_code
        }),
    ))
}

pub(super) async fn run(args: &Revisions) -> anyhow::Result<u8> {
    let outcome = match &args.audit {
        Some(path) => audit(args, path).await,
        None => compare(args).await,
    };
    let (code, report) = outcome.unwrap_or_else(|failure| {
        let (code, diagnostic) = match failure {
            Failure::Input(reason) => (2_u8, reason),
            Failure::Tool(reason) => (3_u8, reason),
        };
        let (target, body) = if args.audit.is_some() {
            ("git_fallible_replay", "source_audit")
        } else {
            ("git_fallible_rust", "comparison")
        };
        let report = json!({
            "target": target, "version": 1, "release_authority": false,
            "exit_code": code, "diagnostic": diagnostic, (body): null
        });
        (code, report)
    });
    println!("{}", ci::encode(&report)?);
    Ok(code)
}
