//! Closed compatibility profiles for larger modules. No supplied source is
//! compiled here and this mode cannot grant a release decision.
mod amounts;
pub mod audit;
mod currency;
mod identity;
mod percentage;
mod source;
mod table;

use parallax_engine::{
    ir::Model,
    verify::{evidence::parse_document, verify, Report},
};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

use crate::digest;
use source::Module;

pub const REVISION: &str = "237fa3c701b91e2421d55fba4245e579705a170e";
const TYPES: &str = "crates/common_utils/src/types.rs";

// These digests are part of the trusted translator. A supplied file cannot
// declare its own approved dependency or choose a less restrictive profile.
pub const FILES: &[(&str, &str)] = &[
    (
        "crates/common_utils/src/types.rs",
        "f296e4cf0a142e4ede9be4e53037dfa4dc2e3ab68167eed4bafebb66abf19646",
    ),
    (
        "crates/common_utils/src/lib.rs",
        "db4f01d6ece7a06e78e53d38afcc28c2e94ef3ce9b025a3cb7f9090c9f3de941",
    ),
    (
        "crates/common_utils/src/errors.rs",
        "a4c46e9f116fc6756f38c577ae62878ef653f1a8e328ede6d830af3cf0959a74",
    ),
    (
        "crates/common_utils/tests/percentage.rs",
        "476d04a590ed9ef4dd1c7bbd23f1865840eb1fe165093e18c56b1e70a59814b8",
    ),
    (
        "crates/common_utils/Cargo.toml",
        "d3aa6bcb3642a4c65755b4c7146521f724578e3aff8770969ba2e43bdf9ae3ec",
    ),
    (
        "crates/common_enums/src/enums.rs",
        "e28be4fbfc0c02ff49256617d89affe033ad87a5bba475b37d81e540de7dd836",
    ),
    (
        "crates/common_enums/src/lib.rs",
        "589b9416c9ea095e7bdb4325f5c59b0af623993827437c84883a73773634d4f6",
    ),
    (
        "crates/common_enums/Cargo.toml",
        "f6461668d5d810fb2afedac149c68d61e9148d7c91079738e6621e2ae3eb1667",
    ),
    (
        "Cargo.toml",
        "66ee38d8b25b848eee4a6ec0afb7c3d5f984ce5153b22ee9b77b702db115fe74",
    ),
    (
        "Cargo.lock",
        "043e5bb539e0fb8abd24a318e7e14bd0ae85461642fe474a24c66b191412c58b",
    ),
];

struct Translation {
    spec: Vec<u8>,
    model: Model,
    native: Value,
    domain: &'static str,
}

#[derive(Serialize)]
struct Prepared {
    version: u32,
    target: &'static str,
    release_authority: bool,
    profile_revision: &'static str,
    contract: String,
    domain: &'static str,
    assumed_build: &'static str,
    source_digests: BTreeMap<&'static str, &'static str>,
    sites: Vec<source::Site>,
    observations_sha256: String,
    observations: Value,
    observations_match: bool,
    specification: String,
    model: String,
}
#[derive(Serialize)]
pub struct Check {
    #[serde(flatten)]
    context: Prepared,
    verification: Report,
    pub exit_code: u8,
}

fn translate(
    files: BTreeMap<String, Vec<u8>>,
    contract: &str,
) -> Result<(Translation, Vec<source::Site>), String> {
    if files.len() != FILES.len() {
        return Err("wrong module inventory".into());
    }
    for &(name, pin) in FILES {
        let bytes = files.get(name).ok_or_else(|| format!("missing {name}"))?;
        if bytes.len() > 1024 * 1024 || digest(bytes) != pin {
            return Err(format!("unreviewed module input: {name}"));
        }
    }
    let mut source = Module::parse(&files[TYPES])?;
    let result = match contract {
        "identity" => identity::lower(&mut source)?,
        "percentage-json" => percentage::map::lower(
            &mut source,
            &Module::parse(&files["crates/common_utils/src/errors.rs"])?,
        )?,
        "percentage-rule" => percentage::rule::lower(
            &mut source,
            &Module::parse(&files["crates/common_utils/src/errors.rs"])?,
        )?,
        "percentage" => percentage::lower(
            &mut source,
            &Module::parse(&files["crates/common_utils/src/errors.rs"])?,
        )?,
        "amounts" => {
            let mut enums = Module::parse(&files["crates/common_enums/src/enums.rs"])?;
            let lowered = amounts::lower(&mut source, &mut enums)?;
            source.sites.extend(enums.sites);
            lowered
        }
        _ => return Err("unknown module contract".into()),
    };
    let mut seen = std::collections::BTreeSet::new();
    source.sites.retain(|s| seen.insert(s.name.clone()));
    Ok((result, source.sites))
}

/// Verify a reviewed translation and compare separately supplied native
/// observations. Matching observations do not authenticate the upstream build.
pub async fn check(
    files: BTreeMap<String, Vec<u8>>,
    contract: String,
    observations: &[u8],
    timeout: u64,
) -> Result<Check, String> {
    let context = prepare(files, contract, observations).await?;
    let verification = verify(
        context.specification.as_bytes(),
        context.model.as_bytes(),
        timeout,
    )
    .await?;
    let exit_code = if context.observations_match {
        verification.exit_code
    } else {
        3
    };
    Ok(Check {
        context,
        verification,
        exit_code,
    })
}

// Both checking and replay must reconstruct the same snapshot and selected
// methods independently of all claims made by a saved report.
async fn prepare(
    files: BTreeMap<String, Vec<u8>>,
    contract: String,
    observations: &[u8],
) -> Result<Prepared, String> {
    let selected = contract.clone();
    let (translation, sites) = tokio::task::spawn_blocking(move || translate(files, &selected))
        .await
        .map_err(|_| "module translation did not complete")??;
    if observations.len() > 65536 {
        return Err("observation input exceeds 64 KiB".into());
    }
    let observed = parse_document(observations)?;
    // Both percentage profiles use the same independently collected calls.
    let key = if contract == "percentage-rule" {
        "percentage"
    } else {
        contract.as_str()
    };
    if observed["version"] != 1 || observed.get(key).is_none() {
        return Err("missing versioned native observations".into());
    }
    let agrees = observed[key] == translation.native;
    let model = serde_json::to_vec(&translation.model).map_err(|e| e.to_string())?;
    Ok(Prepared {
        version: 1,
        target: "rust_module_check",
        release_authority: false,
        profile_revision: REVISION,
        contract,
        domain: translation.domain,
        assumed_build: "common_utils v1 with reviewed dependencies and default library semantics",
        source_digests: FILES.iter().copied().collect(),
        sites,
        observations_sha256: digest(observations),
        observations: translation.native,
        observations_match: agrees,
        specification: String::from_utf8(translation.spec).map_err(|e| e.to_string())?,
        model: String::from_utf8(model).map_err(|e| e.to_string())?,
    })
}
