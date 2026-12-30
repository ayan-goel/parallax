//! Exclude edits that cannot affect a compiled failure before asking an agent.
use anyhow::{ensure, Context, Result};
use parallax_agents::rust_advice::Advice;
use parallax_engine::{
    eval::evaluate,
    ir::{Binding, Expr, Model, Specification},
};
use parallax_rust::{
    inspect::{inspect, inspect_at, Threshold},
    Replay,
};

pub(super) struct Focus {
    pub threshold_results: Vec<Option<bool>>,
    pub options: Vec<Vec<&'static str>>,
}

impl Focus {
    pub fn accepts(&self, advice: &Advice) -> bool {
        self.options
            .get(advice.threshold_index)
            .is_some_and(|ops| ops.contains(&advice.operator.as_str()))
    }
}

pub(super) fn options(
    spec: &[u8],
    candidate: &[u8],
    sites: &[Threshold],
    witness: &Replay,
) -> Result<Focus> {
    let parsed: Specification = serde_json::from_slice(spec)?;
    let path = inspect_at(spec, candidate, &witness.inputs)
        .map_err(anyhow::Error::msg)?
        .point;
    ensure!(
        path.output == witness.observed[1].to_string()
            && path.threshold_results.len() == sites.len(),
        "inspection and compiled witness differ"
    );
    let mut options = vec![Vec::new(); sites.len()];
    for (index, site) in sites.iter().enumerate() {
        // An edit to an unreached total comparison cannot select its own path.
        let Some(current) = path.threshold_results[index] else {
            continue;
        };
        let n: u64 = path.inputs[&site.input].parse()?;
        let limit = site.value;
        let alternatives = [
            ("<", n < limit),
            ("<=", n <= limit),
            (">", n > limit),
            (">=", n >= limit),
            ("==", n == limit),
            ("!=", n != limit),
        ];
        let flips: Vec<_> = alternatives
            .into_iter()
            .filter_map(|(op, result)| {
                (result != current && candidate.len() + op.len() <= 16384 + site.operator.len())
                    .then_some(op)
            })
            .collect();
        // All flipped operators give the same Boolean at this input. Recheck
        // one representative per reached site, without a solver or compiler.
        let Some(first) = flips.first() else { continue };
        let (_, edited) = super::edit(candidate, sites, index, first)?;
        let expression = inspect(spec, &edited)
            .map_err(anyhow::Error::msg)?
            .return_expression;
        let model = Model {
            version: 1,
            bindings: vec![
                Binding {
                    name: parsed.outputs[0].name.clone(),
                    value: Expr::U64(witness.observed[0]),
                },
                Binding {
                    name: parsed.outputs[1].name.clone(),
                    value: expression,
                },
            ],
        };
        let point = evaluate(&parsed, &model, &path.inputs).map_err(anyhow::Error::msg)?;
        let check = point
            .checks
            .get(&witness.id)
            .context("missing target observation")?;
        if check.when == Some(true) && check.assertion == Some(true) {
            options[index] = flips;
        }
    }
    Ok(Focus {
        threshold_results: path.threshold_results,
        options,
    })
}
