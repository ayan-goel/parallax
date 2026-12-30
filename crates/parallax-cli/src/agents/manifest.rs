//! Keep stateful strategy inputs bound to the reviewed files, even when
//! expansion would normalize whitespace or discard the system partition.
use parallax_engine::{system, verify::evidence::parse_document};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{borrow::Cow, path::Path};

use crate::{read, MAX_BYTES};

pub(super) struct Manifest {
    pub bytes: Vec<u8>,
    state: Option<Value>,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl Manifest {
    pub async fn prepare(
        spec: Vec<u8>,
        path: Option<&Path>,
    ) -> anyhow::Result<Result<Self, String>> {
        let Some(path) = path else {
            return Ok(Ok(Self {
                bytes: spec,
                state: None,
            }));
        };
        let system = read(path, MAX_BYTES).await?;
        let bytes = match system::obligations(&spec, &system) {
            Ok(bytes) => bytes,
            Err(reason) => return Ok(Err(reason)),
        };
        if bytes.len() as u64 > MAX_BYTES {
            return Ok(Err("expanded strategy manifest exceeds 1 MiB".into()));
        }
        let state = json!({"original_spec_sha256":digest(&spec),"system_sha256":digest(&system),
            "expanded_spec_sha256":digest(&bytes)});
        Ok(Ok(Self {
            bytes,
            state: Some(state),
        }))
    }

    pub fn stamp(&self, value: &mut Value) {
        if let Some(state) = &self.state {
            value["version"] = 2.into();
            value["state"] = state.clone();
        }
    }

    // The prompt uses the expanded manifest. Include the two raw identities
    // locally so distinct files with the same expansion never share a reply.
    pub fn session_binding(&self) -> Option<Vec<u8>> {
        self.state
            .as_ref()
            .map(|state| state.to_string().into_bytes())
    }

    pub fn print(&self, report: &impl Serialize) -> anyhow::Result<()> {
        if self.state.is_some() {
            let mut value = serde_json::to_value(report)?;
            self.stamp(&mut value);
            println!("{}", serde_json::to_string_pretty(&value)?);
        } else {
            println!("{}", serde_json::to_string_pretty(report)?);
        }
        Ok(())
    }

    // Only the locally reconstructed identity permits unwrapping. The
    // ordinary strategy auditor still checks every generated claim and query.
    pub fn unwrap<'a>(&self, saved: &'a [u8]) -> Result<Cow<'a, [u8]>, String> {
        let Some(state) = &self.state else {
            return Ok(Cow::Borrowed(saved));
        };
        let mut doc = parse_document(saved)?;
        if doc["version"] != 2 || doc["state"] != *state {
            return Err("state inputs or strategy version differ".into());
        }
        doc.as_object_mut()
            .ok_or("expected a state strategy object")?
            .remove("state");
        doc["version"] = 1.into();
        serde_json::to_vec(&doc)
            .map(Cow::Owned)
            .map_err(|e| e.to_string())
    }

    pub fn reject_audit(&self, target: &str, saved: &[u8], reason: String) -> anyhow::Result<u8> {
        self.print(
            &json!({"target":target,"release_authority":false,"exit_code":2,
            "saved_exit_code":null,"report_sha256":digest(saved),"diagnostic":reason}),
        )?;
        Ok(2)
    }
}
