//! The rule depends only on parse success, binary64 bits, separator presence,
//! trimmed byte length and the declared u8 precision. Quantify over the full
//! summary domain instead of assuming any particular set of reachable strings.
use super::{Case, Contract, Module, Parser, Translation, INVALID};
use crate::modules::source::require;
use parallax_engine::{
    eval::Evaluator,
    ir::{Binding, Expr, Model},
};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../../../examples/module-contracts/percentage-rule.json");

fn var(name: &str) -> Box<Expr> {
    Box::new(Expr::Ref(name.into()))
}
fn bind(name: &str, value: Expr) -> Binding {
    Binding {
        name: name.into(),
        value,
    }
}

impl Parser {
    pub(super) fn symbolic(&self) -> Result<Model, String> {
        require(
            self.min.to_bits() == 0
                && self.max.is_finite()
                && self.max.is_sign_positive()
                && self.separator == '.'
                && self.trim == '0',
            "unsupported floating range or summary primitives",
        )?;
        // Nonnegative IEEE binary64 encodings sort as unsigned integers.
        // A finite upper bound excludes positive infinity and positive NaNs.
        // Negative zero alone on the signed half compares equal to zero.
        let within = Expr::Or(
            Box::new(Expr::Eq(
                var("bits"),
                Box::new(Expr::U64((-0.0_f64).to_bits())),
            )),
            Box::new(Expr::Le(
                var("bits"),
                Box::new(Expr::U64(self.max.to_bits())),
            )),
        );
        let precision = Expr::If(
            var("dotted"),
            Box::new(Expr::Le(var("length"), var("precision"))),
            Box::new(Expr::Bool(true)),
        );
        let valid = Expr::If(
            var("within"),
            var("precision_valid"),
            Box::new(Expr::Bool(false)),
        );
        Ok(Model {
            version: 1,
            bindings: vec![
                bind("within", within),
                bind("precision_valid", precision),
                bind("valid", valid),
                bind(
                    "ok",
                    Expr::If(var("parsed"), var("valid"), Box::new(Expr::Bool(false))),
                ),
                bind(
                    "value_bits",
                    Expr::If(var("ok"), var("bits"), Box::new(Expr::U64(0))),
                ),
                bind("invalid", Expr::Not(var("ok"))),
            ],
        })
    }
}

fn observe(eval: &Evaluator<'_>, row: Case) -> Result<Value, String> {
    let number = row.raw.parse::<f64>();
    let fraction = row
        .raw
        .rsplit_once('.')
        .map(|(_, tail)| tail.trim_end_matches('0'));
    let inputs = [
        number.is_ok().to_string(),
        number.map_or(0, f64::to_bits).to_string(),
        fraction.is_some().to_string(),
        fraction.map_or(0, str::len).to_string(),
        row.precision.to_string(),
    ];
    let point = eval.ordered(&inputs)?;
    match (
        point.outputs["ok"].as_deref(),
        point.outputs["invalid"].as_deref(),
    ) {
        (Some("true"), Some("false")) => Ok(json!({"ok":true,"bits":point.outputs["value_bits"]})),
        (Some("false"), Some("true")) => Ok(json!({"ok":false,"error":INVALID})),
        _ => Err("invalid result tag".into()),
    }
}

pub(in crate::modules) fn lower(
    module: &mut Module,
    errors: &Module,
) -> Result<Translation, String> {
    let model = Parser::read(module, errors)?.symbolic()?;
    let spec = serde_json::from_slice(SPEC).map_err(|e| e.to_string())?;
    let eval = Evaluator::new(&spec, &model)?;
    let cases: Contract<Case> = serde_json::from_slice(include_bytes!(
        "../../../../../examples/module-contracts/percentage.json"
    ))
    .map_err(|e| e.to_string())?;
    let observations = cases
        .cases
        .into_iter()
        .map(|row| observe(&eval, row))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Translation{spec:SPEC.to_vec(),model,native:Value::Array(observations),
        domain:"all binary64 parse summaries, byte lengths and u8 precision limits. Assumes deterministic Rust string primitives"})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parser(max: f64) -> Parser {
        Parser {
            min: 0.0,
            max,
            separator: '.',
            trim: '0',
        }
    }

    #[test]
    fn unsigned_membership_matches_ieee_comparison_for_signed_zeroes_and_nonfinite_values() {
        let spec = serde_json::from_slice(SPEC).unwrap();
        let eval = Evaluator::new(&spec, &parser(100.).symbolic().unwrap()).unwrap();
        for bits in [
            0,
            1,
            1 << 63,
            (1 << 63) + 1,
            100f64.to_bits() - 1,
            100f64.to_bits(),
            100f64.to_bits() + 1,
            f64::INFINITY.to_bits(),
            f64::NEG_INFINITY.to_bits(),
            f64::NAN.to_bits(),
            u64::MAX,
        ] {
            for (dot, len, p) in [(true, 255, 255), (true, 256, 255), (false, u64::MAX, 0)] {
                let valid = (0.0..=100.0).contains(&f64::from_bits(bits)) && (!dot || len <= p);
                let point = eval
                    .ordered(&[
                        "true".into(),
                        bits.to_string(),
                        dot.to_string(),
                        len.to_string(),
                        p.to_string(),
                    ])
                    .unwrap();
                assert_eq!(point.outputs["ok"], Some(valid.to_string()));
                assert_eq!(point.outputs["invalid"], Some((!valid).to_string()));
                if valid {
                    assert_eq!(point.outputs["value_bits"], Some(bits.to_string()));
                }
            }
        }
        assert!(parser(f64::INFINITY).symbolic().is_err());
    }

    #[tokio::test]
    async fn a_synthetic_bound_edit_cannot_define_its_own_oracle() {
        for (upper, exit) in [(100., 0), (99., 1)] {
            let model = serde_json::to_vec(&parser(upper).symbolic().unwrap()).unwrap();
            let report = parallax_engine::verify::verify(SPEC, &model, 5000)
                .await
                .unwrap();
            assert_eq!(report.exit_code, exit);
            assert_eq!(report.results.len(), 3);
        }
    }
}
