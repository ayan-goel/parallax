//! Type-check draft requirements and replay the author's hypothetical examples.
//! No model provider, solver, executable source or approval is involved here.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use anyhow::{bail, ensure, Context, Result};
use parallax_engine::{
    eval::evaluate,
    ir::{Binding, Expr, Field, Model, Specification, Type},
};
use serde::{
    de::{MapAccess, Visitor},
    Deserialize, Deserializer, Serialize,
};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    pub version: u32,
    pub spec: Specification,
    pub annotations: Vec<Annotation>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Annotation {
    pub id: String,
    /// One-based, inclusive range in the submitted context.
    pub source_lines: [usize; 2],
    pub assumptions: Vec<String>,
    pub positive: Example,
    pub negative: Example,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Example {
    #[serde(deserialize_with = "unique_values")]
    pub inputs: BTreeMap<String, String>,
    #[serde(deserialize_with = "unique_values")]
    pub outputs: BTreeMap<String, String>,
}

// A last-write-wins map could silently change a proposed boundary example.
fn unique_values<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<BTreeMap<String, String>, D::Error> {
    struct Values;
    impl<'de> Visitor<'de> for Values {
        type Value = BTreeMap<String, String>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("distinct names with string values")
        }

        fn visit_map<A: MapAccess<'de>>(
            self,
            mut map: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut values = BTreeMap::new();
            while let Some((name, value)) = map.next_entry()? {
                if values.insert(name, value).is_some() {
                    return Err(serde::de::Error::custom("duplicate example field"));
                }
            }
            Ok(values)
        }
    }
    deserializer.deserialize_map(Values)
}

impl Example {
    fn constant(&self, field: &Field) -> Result<Binding> {
        let text = self.outputs.get(&field.name).context("missing output")?;
        let value = match field.ty {
            Type::Bool => Expr::Bool(text.parse().context("expected Boolean output")?),
            Type::U64 if text.bytes().all(|b| b.is_ascii_digit()) => {
                Expr::U64(text.parse().context("expected u64 output")?)
            }
            _ => bail!("expected a Boolean or unsigned decimal output"),
        };
        Ok(Binding {
            name: field.name.clone(),
            value,
        })
    }

    fn check(&self, spec: &Specification, id: &str, expected: bool) -> Result<()> {
        ensure!(
            self.outputs.len() == spec.outputs.len(),
            "wrong output count"
        );
        // Only this example supplies output values. Compile the full manifest
        // with the same isolation and arithmetic semantics used by verification.
        let model = Model {
            version: 1,
            bindings: spec
                .outputs
                .iter()
                .map(|f| self.constant(f))
                .collect::<Result<_>>()?,
        };
        let point = evaluate(spec, &model, &self.inputs)
            .map_err(|_| anyhow::anyhow!("invalid typed specification or example inputs"))?;
        let observed = point.checks.get(id).context("unknown requirement")?;
        ensure!(
            observed.when == Some(true),
            "example must activate the guard"
        );
        ensure!(
            observed.assertion == Some(expected),
            "example assertion must be defined and {expected}"
        );
        Ok(())
    }
}

/// Check well-formed citations and contrasting examples for each draft claim.
/// This cannot establish that a citation justifies its formal interpretation.
pub fn validate(context: &str, bytes: &[u8]) -> Result<Proposal> {
    ensure!(
        context.len() <= 16 * 1024 && !context.trim().is_empty(),
        "expected nonempty context up to 16 KiB"
    );
    ensure!(bytes.len() <= 64 * 1024, "proposal exceeds 64 KiB");
    // Avoid echoing arbitrary provider content in parse errors.
    let proposal: Proposal = serde_json::from_slice(bytes).map_err(|e| {
        anyhow::anyhow!(
            "invalid proposal JSON at line {}, column {}",
            e.line(),
            e.column()
        )
    })?;
    let spec = &proposal.spec;
    ensure!(
        proposal.version == 1 && spec.version == 1,
        "expected proposal and manifest v1"
    );
    ensure!(!spec.requirements.is_empty(), "proposal needs requirements");
    ensure!(
        spec.inputs
            .iter()
            .chain(&spec.outputs)
            .all(|f| f.ty != Type::U128),
        "example inputs and outputs support bool and u64 only"
    );
    let mut pending = BTreeSet::new();
    for req in &spec.requirements {
        ensure!(!req.approved, "proposed requirements must be unapproved");
        ensure!(pending.insert(req.id.as_str()), "duplicate requirement");
    }
    let lines: Vec<_> = context.lines().collect();
    for (index, item) in proposal.annotations.iter().enumerate() {
        ensure!(
            pending.remove(item.id.as_str()),
            "unknown or duplicate annotation {index}"
        );
        let [start, end] = item.source_lines;
        ensure!(
            start > 0
                && start <= end
                && end <= lines.len()
                && lines[start - 1..end]
                    .iter()
                    .any(|line| !line.trim().is_empty()),
            "invalid source lines in annotation {index}"
        );
        ensure!(
            !item.assumptions.is_empty() && item.assumptions.iter().all(|s| !s.trim().is_empty()),
            "expected nonempty assumptions in annotation {index}"
        );
        item.positive
            .check(spec, &item.id, true)
            .with_context(|| format!("annotation {index} positive example"))?;
        item.negative
            .check(spec, &item.id, false)
            .with_context(|| format!("annotation {index} negative example"))?;
    }
    ensure!(pending.is_empty(), "missing requirement annotation");
    Ok(proposal)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    const CONTEXT: &str = include_str!("../../../examples/agents/context.txt");
    const DRAFT: &[u8] = include_bytes!("../../../examples/agents/draft.json");

    fn changed(path: &str, replacement: Value) -> Vec<u8> {
        let mut draft: Value = serde_json::from_slice(DRAFT).unwrap();
        let entry = draft.pointer_mut(path).unwrap();
        assert_ne!(*entry, replacement);
        *entry = replacement;
        serde_json::to_vec(&draft).unwrap()
    }

    #[test]
    fn examples_activate_different_sides_of_the_discount_boundary() {
        let draft = validate(CONTEXT, DRAFT).unwrap();
        assert!(draft.spec.requirements.iter().all(|r| !r.approved));
        assert_eq!(
            draft.annotations[0].positive.inputs["monthly_volume"],
            "100000000"
        );
        assert_eq!(
            draft.annotations[1].positive.inputs["monthly_volume"],
            "100000001"
        );
        let mut reordered = json!(draft);
        reordered["annotations"].as_array_mut().unwrap().reverse();
        validate(CONTEXT, &serde_json::to_vec(&reordered).unwrap()).unwrap();
    }

    #[test]
    fn reject_copied_approval_and_incomplete_or_ambiguous_provenance() {
        let draft: Value = serde_json::from_slice(DRAFT).unwrap();
        for (path, value) in [
            ("/version", json!(2)),
            ("/spec/requirements", json!([])),
            ("/spec/requirements/0/approved", json!(true)),
            ("/spec/requirements/1/id", json!("FEE-01")),
            ("/annotations", json!([draft["annotations"][0]])),
            ("/annotations/1/id", json!("FEE-01")),
            ("/annotations/1/id", json!("UNBOUND")),
            ("/annotations/1/assumptions", json!([])),
            ("/annotations/1/assumptions", json!(["stated", " "])),
            ("/annotations/1/source_lines", json!([0, 1])),
            ("/annotations/1/source_lines", json!([9, 2])),
            ("/annotations/1/source_lines", json!([5, 5])),
            (
                "/annotations/1/source_lines",
                json!([1, CONTEXT.lines().count() + 1]),
            ),
        ] {
            assert!(validate(CONTEXT, &changed(path, value)).is_err(), "{path}");
        }
        assert!(validate(" ", DRAFT).is_err());
        assert!(validate(&"x".repeat(16 * 1024 + 1), DRAFT).is_err());
        assert!(validate(CONTEXT, &[b' '; 64 * 1024 + 1]).is_err());
    }

    #[test]
    fn guard_misses_undefined_assertions_and_wrong_values_cannot_count_as_examples() {
        for (path, value) in [
            ("/annotations/0/positive/outputs/new_fee", json!("250")),
            ("/annotations/0/negative/outputs/new_fee", json!("290")),
            (
                "/annotations/1/positive/inputs/monthly_volume",
                json!("100000000"),
            ),
            ("/annotations/1/negative/inputs/enterprise", json!("false")),
            ("/annotations/0/negative/inputs", json!({})),
            (
                "/annotations/0/negative/outputs",
                json!({"new_fee":"250","other":"290"}),
            ),
            (
                "/annotations/0/negative/outputs/new_fee",
                json!("18446744073709551616"),
            ),
            ("/annotations/0/negative/outputs/new_fee", json!("+250")),
            ("/spec/inputs/0/type", json!("u128")),
            ("/spec/requirements/1/assert", json!({"ref":"unbound"})),
            (
                "/spec/requirements/1/when",
                json!({"defined":{"ref":"new_fee"}}),
            ),
            // Positive is still true. Negative now divides by zero instead of returning false.
            (
                "/spec/requirements/1/assert",
                json!({"if":[
                    {"eq":[{"ref":"new_fee"},{"u64":250}]},
                    {"bool":true},
                    {"eq":[{"div":[{"ref":"amount"},0]},{"u64":0}]}
                ]}),
            ),
        ] {
            assert!(validate(CONTEXT, &changed(path, value)).is_err(), "{path}");
        }
    }

    #[test]
    fn duplicate_example_fields_are_rejected_before_last_write_can_win() {
        let original = std::str::from_utf8(DRAFT).unwrap();
        for key in ["amount", "old_fee"] {
            let field = format!(r#""{key}": "#);
            let duplicate = original.replacen(&field, &format!(r#"{field}"0", {field}"#), 1);
            assert_ne!(duplicate, original);
            assert!(validate(CONTEXT, duplicate.as_bytes()).is_err());
        }
    }

    #[test]
    fn boolean_observations_require_boolean_strings() {
        let mut draft = json!({
            "version":1, "spec":{
                "version":1, "scope":"One flag",
                "inputs":[{"name":"member","type":"bool"}],
                "outputs":[{"name":"eligible","type":"bool"}],
                "requirements":[{
                    "id":"MEMBER", "revision":1, "required":true, "approved":false,
                    "description":"Eligibility follows membership.",
                    "assert":{"eq":[{"ref":"eligible"},{"ref":"member"}]}
                }]
            },
            "annotations":[{
                "id":"MEMBER", "source_lines":[1,1], "assumptions":["Membership is known."],
                "positive":{"inputs":{"member":"true"},"outputs":{"eligible":"true"}},
                "negative":{"inputs":{"member":"true"},"outputs":{"eligible":"false"}}
            }]
        });
        let context = "Members are eligible.";
        validate(context, &serde_json::to_vec(&draft).unwrap()).unwrap();
        draft["annotations"][0]["negative"]["outputs"]["eligible"] = json!("0");
        assert!(validate(context, &serde_json::to_vec(&draft).unwrap()).is_err());
    }
}
