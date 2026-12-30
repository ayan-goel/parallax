//! Finite specialization. The reviewed expected rows form the assertions.
//! Only independently evaluated source rows may populate the model.
use super::{source::require, Translation};
use parallax_engine::ir::{Binding, Expr, Field, Model, Requirement, Specification, Type};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Contract<T> {
    pub version: u32,
    pub revision: u32,
    pub approved: bool,
    pub scope: String,
    pub cases: Vec<T>,
}

pub(super) struct Row {
    pub id: String,
    pub expected: Vec<u64>,
    pub computed: Vec<u64>,
    pub observed: Value,
}

fn field(name: &str) -> Field {
    Field {
        name: name.into(),
        ty: Type::U64,
    }
}
fn eq(left: Expr, right: u64) -> Expr {
    Expr::Eq(Box::new(left), Box::new(Expr::U64(right)))
}
fn selects(i: usize) -> Expr {
    eq(Expr::Ref("case_index".into()), i as u64)
}

impl<T> Contract<T> {
    pub fn lower(
        self,
        domain: &'static str,
        fields: &[&str],
        count: usize,
        mut translate: impl FnMut(T) -> Result<Row, String>,
    ) -> Result<Translation, String> {
        require(
            self.version == 1
                && self.revision == 1
                && self.approved
                && self.cases.len() == count
                && (1..=16).contains(&count),
            "incomplete or unreviewed finite domain",
        )?;
        let rows = self
            .cases
            .into_iter()
            .map(&mut translate)
            .collect::<Result<Vec<_>, _>>()?;
        let mut requirements = vec![];
        for (i, row) in rows.iter().enumerate() {
            require(
                row.expected.len() == fields.len() && row.computed.len() == fields.len(),
                "incomplete row",
            )?;
            let assertion = fields
                .iter()
                .zip(&row.expected)
                .map(|(name, &value)| eq(Expr::Ref((*name).into()), value))
                .reduce(|a, b| Expr::And(Box::new(a), Box::new(b)))
                .ok_or("empty result")?;
            requirements.push(Requirement {
                id: row.id.clone(),
                revision: self.revision,
                description: format!("Reproduce the reviewed observation for case {i}."),
                approved: self.approved,
                required: true,
                when: selects(i),
                assert: assertion,
            });
        }
        let spec = Specification {
            version: 1,
            scope: self.scope,
            inputs: vec![field("case_index")],
            outputs: fields.iter().map(|n| field(n)).collect(),
            definitions: vec![],
            requirements,
        };
        let bindings = fields
            .iter()
            .enumerate()
            .map(|(j, name)| {
                // The default is undefined. An unlisted index has no observation
                // and cannot inherit the final published case.
                let missing = Expr::Div(Box::new(Expr::U64(0)), 0);
                let value = rows
                    .iter()
                    .enumerate()
                    .rev()
                    .fold(missing, |fallback, (i, r)| {
                        Expr::If(
                            Box::new(selects(i)),
                            Box::new(Expr::U64(r.computed[j])),
                            Box::new(fallback),
                        )
                    });
                Binding {
                    name: (*name).into(),
                    value,
                }
            })
            .collect();
        Ok(Translation {
            spec: serde_json::to_vec(&spec).map_err(|e| e.to_string())?,
            model: Model {
                version: 1,
                bindings,
            },
            native: Value::Array(rows.into_iter().map(|row| row.observed).collect()),
            domain,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parallax_engine::eval::Evaluator;
    use parallax_engine::policy::Outcome;

    #[tokio::test]
    async fn incorrect_observation_refutes_only_its_own_guard() {
        let contract = Contract {
            version: 1,
            revision: 1,
            approved: true,
            scope: "synthetic rows".into(),
            cases: vec![0, 1, 2],
        };
        let translated = contract
            .lower("three cases", &["value"], 3, |i| {
                Ok(Row {
                    id: format!("ROW-{i}"),
                    expected: vec![i],
                    computed: vec![if i == 1 { 7 } else { i }],
                    observed: Value::Null,
                })
            })
            .unwrap();
        let model = serde_json::to_vec(&translated.model).unwrap();
        let verified = parallax_engine::verify::verify(&translated.spec, &model, 5000)
            .await
            .unwrap();
        assert_eq!(verified.exit_code, 1);
        assert_eq!(
            verified
                .results
                .iter()
                .map(|r| r.outcome)
                .collect::<Vec<_>>(),
            [Outcome::Proven, Outcome::Refuted, Outcome::Proven]
        );
        let spec = serde_json::from_slice(&translated.spec).unwrap();
        let eval = Evaluator::new(&spec, &translated.model).unwrap();
        let outside = eval.ordered(&["3".into()]).unwrap();
        assert_eq!(outside.outputs["value"], None);
        assert!(outside.checks.values().all(|r| r.when == Some(false)));
    }
}
