//! JSON responses use named fields, including inside the model and manifest.

use anyhow::{ensure, Result};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

/// Parse the typed bytes first to preserve duplicate-key rejection. Serde also
/// accepts positional arrays for structs, so compare the supplied fields with
/// the typed JSON shape. Absent fields may still use documented defaults.
pub(crate) fn decode<T: DeserializeOwned + Serialize>(bytes: &[u8], label: &str) -> Result<T> {
    // Never quote provider content in diagnostics.
    let parsed: T = serde_json::from_slice(bytes).map_err(|e| {
        anyhow::anyhow!(
            "invalid {label} JSON at line {}, column {}",
            e.line(),
            e.column()
        )
    })?;
    let invalid = || anyhow::anyhow!("invalid {label} JSON");
    let actual: Value = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    let named = serde_json::to_value(&parsed).map_err(|_| invalid())?;
    ensure!(
        matches_fields(&actual, &named),
        "invalid {label} JSON, expected named fields"
    );
    Ok(parsed)
}

fn matches_fields(actual: &Value, named: &Value) -> bool {
    match (actual, named) {
        (Value::Object(a), Value::Object(b)) => a
            .iter()
            .all(|(k, v)| b.get(k).is_some_and(|expected| matches_fields(v, expected))),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(v, expected)| matches_fields(v, expected))
        }
        _ => actual == named,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{advice::Advice, parse_review, proposal};
    use serde_json::json;

    #[test]
    fn reject_positional_reports_and_private_fields_without_echoing_them() {
        let err = parse_review(br#"[["private data"],[],[]]"#).unwrap_err();
        assert!(!err.to_string().contains("private data"));
        let raw = br#"{"explanation":"cases","hints":[],"plan":[1,"R",[{"bool":true},{"bool":false}]],"replacement":null}"#;
        assert!(decode::<Advice>(raw, "advice").is_err());
    }

    #[test]
    fn proposals_require_named_fields_even_for_nested_structs() {
        let mut p: Value =
            serde_json::from_str(include_str!("../../../examples/agents/draft.json")).unwrap();
        let positional = json!([1, p["spec"], p["annotations"]]);
        assert!(proposal::decode(&serde_json::to_vec(&positional).unwrap()).is_err());
        p["spec"]["inputs"][0] = json!(["amount", "u64"]);
        assert!(proposal::decode(&serde_json::to_vec(&p).unwrap()).is_err());
    }

    #[test]
    fn preserve_optional_defaults_and_expression_arrays() {
        let spec = json!({
            "version":1, "scope":"synthetic", "inputs":[], "outputs":[],
            "requirements":[{"id":"R", "revision":1, "description":"example",
                "required":true, "approved":false, "assert":{"eq":[{"u64":0},{"u64":0}]}}]
        });
        let p = json!({"version":1, "spec":spec, "annotations":[]});
        let parsed = proposal::decode(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert!(parsed.spec.definitions.is_empty());
        assert_eq!(
            json!(parsed.spec.requirements[0].when),
            json!({"bool":true})
        );
    }
}
