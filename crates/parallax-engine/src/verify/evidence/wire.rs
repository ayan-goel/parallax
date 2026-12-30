//! Parse the saved wire format separately from live verifier results.
//! Historical strings never become a decision or executable solver input.

use std::{collections::BTreeMap, fmt};

use serde::{
    de::{Error, MapAccess, SeqAccess, Visitor},
    Deserialize, Deserializer, Serialize,
};
use serde_json::Value;

use crate::ir::{Field, Requirement};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Saved {
    pub(super) decision: String,
    pub(super) exit_code: u8,
    pub(super) version: u32,
    pub(super) target: String,
    pub(super) engine_version: String,
    pub(super) spec_sha256: String,
    pub(super) model_sha256: String,
    pub(super) scope: String,
    pub(super) inputs: Vec<Field>,
    pub(super) outputs: Vec<Field>,
    pub(super) timeout_ms: u64,
    pub(super) solver_version: Option<String>,
    pub(super) diagnostic: Option<String>,
    pub(super) results: Vec<Finding>,
    pub(super) smt_prefix: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) cache: Option<CacheSummary>,
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Finding {
    #[serde(flatten)]
    pub(super) requirement: Requirement,
    pub(super) outcome: String,
    pub(super) reason: Option<String>,
    #[serde(deserialize_with = "witness")]
    pub(super) witness: Option<Value>,
    pub(super) queries: Vec<Query>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) cache: Option<CacheRecord>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Query {
    pub(super) purpose: String,
    pub(super) elapsed_ms: u128,
    pub(super) suffix: String,
    pub(super) status: String,
    pub(super) assignment: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CacheSummary {
    pub(super) forced_fresh: bool,
    pub(super) fresh: usize,
    pub(super) reused: usize,
    pub(super) solver_calls: usize,
    pub(super) elapsed_ms: u128,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CacheRecord {
    pub(super) key: String,
    pub(super) reused: bool,
    pub(super) reason: String,
    pub(super) solver_calls: usize,
    pub(super) origin_spec_sha256: String,
    pub(super) origin_model_sha256: String,
    pub(super) smt_prefix: String,
}

// Verify the observation shape here. The caller independently reproduces all
// map entries from the original manifest, computation and assignment.
fn witness<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    #[derive(Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    struct Witness {
        inputs: BTreeMap<String, String>,
        outputs: BTreeMap<String, Option<String>>,
        checks: BTreeMap<String, Observation>,
    }

    #[derive(Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    struct Observation {
        when: Option<bool>,
        assertion: Option<bool>,
    }

    Option::<Witness>::deserialize(deserializer)?
        .map(serde_json::to_value)
        .transpose()
        .map_err(D::Error::custom)
}

/// Decode a bounded evidence document with distinct object keys at every level.
/// Wrapper auditors must still validate the exact shape and semantics.
pub fn parse_document(bytes: &[u8]) -> Result<Value, String> {
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("evidence report exceeds 16 MiB".into());
    }
    serde_json::from_slice::<Unique>(bytes)
        .map(|v| v.0)
        .map_err(|e| e.to_string())
}

pub(super) fn parse(bytes: &[u8]) -> Result<Saved, String> {
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("evidence report exceeds 16 MiB".into());
    }
    let saved: Saved =
        serde_json::from_slice(bytes).map_err(|e| format!("invalid evidence report: {e}"))?;
    let cached = match saved.version {
        1 => false,
        2 => true,
        v => return Err(format!("unsupported evidence version {v}")),
    };
    if saved.cache.is_some() != cached || saved.results.iter().any(|r| r.cache.is_some() != cached)
    {
        return Err("cache fields do not match the report version".into());
    }

    // Serde accepts omitted nullable fields, default guards and positional
    // arrays for structs. Require the exact emitted object shape, allowing
    // only changes in whitespace and key order. Parse typed u128 times from
    // the original bytes, never through a generic JSON number.
    let original = parse_document(bytes)?;
    let encoded = serde_json::to_vec(&saved).map_err(|e| e.to_string())?;
    let canonical: Value = serde_json::from_slice(&encoded).map_err(|e| e.to_string())?;
    if original != canonical {
        return Err("missing or unexpected evidence fields".into());
    }
    Ok(saved)
}

// Value and BTreeMap normally collapse repeated keys. Check every object,
// including dynamic witness maps and keys with equivalent Unicode escapes.
struct Unique(Value);

impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(UniqueVisitor)
    }
}

struct UniqueVisitor;

impl<'de> Visitor<'de> for UniqueVisitor {
    type Value = Unique;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON with distinct object keys")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Unique, A::Error> {
        let mut fields = serde_json::Map::new();
        while let Some(name) = map.next_key::<String>()? {
            if fields.contains_key(&name) {
                return Err(A::Error::custom("duplicate evidence field"));
            }
            fields.insert(name, map.next_value::<Unique>()?.0);
        }
        Ok(Unique(Value::Object(fields)))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Unique, A::Error> {
        let mut items = Vec::new();
        while let Some(value) = seq.next_element::<Unique>()? {
            items.push(value.0);
        }
        Ok(Unique(Value::Array(items)))
    }

    fn visit_str<E>(self, value: &str) -> Result<Unique, E> {
        Ok(Unique(value.into()))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Unique, E> {
        Ok(Unique(value.into()))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Unique, E> {
        Ok(Unique(value.into()))
    }

    fn visit_bool<E>(self, value: bool) -> Result<Unique, E> {
        Ok(Unique(value.into()))
    }

    fn visit_unit<E>(self) -> Result<Unique, E> {
        Ok(Unique(Value::Null))
    }
}
