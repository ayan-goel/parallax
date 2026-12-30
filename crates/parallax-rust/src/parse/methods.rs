//! Whole-body helper methods on primitive u64 parameters only.
use super::{end, name, number, Inputs};
use parallax_engine::ir::{Expr, Type};
use syn::{parenthesized, parse::ParseStream, Error, Result, Token};

impl Inputs<'_> {
    pub(super) fn method(&self, body: ParseStream) -> Result<Expr> {
        let receiver = Box::new(self.arg(body, Type::U64)?);
        body.parse::<Token![.]>()?;
        let method = name(body)?;
        let args;
        parenthesized!(args in body);
        let result = if method == "div_ceil" {
            let divisor = number(&args)?;
            if divisor == 0 {
                return Err(Error::new(method.span(), "expected a positive divisor"));
            }
            // Widen before rounding up so MAX + (d - 1) cannot wrap.
            // For d >= 1 the quotient never exceeds the original u64.
            let numerator = Expr::Add(
                Box::new(Expr::Wide(receiver)),
                Box::new(Expr::Wide(Box::new(Expr::U64(divisor - 1)))),
            );
            Expr::Narrow(Box::new(Expr::Div(Box::new(numerator), divisor)))
        } else if method == "saturating_add" {
            let rhs = Box::new(self.arg(&args, Type::U64)?);
            // Both operands are total. The checked sum is undefined only on
            // overflow. Rust clamps that case to MAX, even outside a site's guard.
            let sum = Box::new(Expr::Add(receiver, rhs));
            Expr::If(
                Box::new(Expr::Defined(sum.clone())),
                sum,
                Box::new(Expr::U64(u64::MAX)),
            )
        } else {
            return Err(Error::new(method.span(), "unsupported helper method"));
        };
        end(&args)?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use crate::parse::{translate_with, Grammar};
    use parallax_engine::{
        eval::evaluate,
        ir::{Binding, Model, Specification},
    };
    use std::collections::BTreeMap;

    fn spec() -> Specification {
        serde_json::from_slice(include_bytes!("../../../../examples/fees/spec.json")).unwrap()
    }

    fn lower(body: &str, grammar: Grammar) -> Result<Binding, String> {
        let source =
            format!("pub fn f(amount:u64, monthly_volume:u64, enterprise:bool)->u64 {{ {body} }}");
        let function = translate_with(source.as_bytes(), &spec().inputs, grammar)?;
        Ok(Binding {
            name: "old_fee".into(),
            value: function.value,
        })
    }

    #[test]
    fn methods_are_total_single_expressions_exclusive_to_helpers() {
        for body in [
            "amount.div_ceil(2)",
            "amount.saturating_add(monthly_volume)",
        ] {
            assert!(lower(body, Grammar::Method).is_ok());
            for grammar in [Grammar::Branches, Grammar::Guards, Grammar::Chains] {
                assert!(lower(body, grammar).is_err());
            }
        }
        for body in [
            "amount.div_ceil(0)",
            "amount.div_ceil(2u64)",
            "amount.div_ceil(monthly_volume)",
            "amount.div_ceil(2, 3)",
            "amount.div_ceil(18446744073709551616)",
            "enterprise.div_ceil(2)",
            "amount.saturating_add(enterprise)",
            "amount.saturating_add(1)",
            "unknown.saturating_add(amount)",
            "amount.wrapping_add(monthly_volume)",
            "amount.saturating_add(amount).div_ceil(2)",
            "amount.div_ceil(2); amount",
            "amount.div_ceil(2) } pub fn extra() -> u64 { 1",
            "if enterprise { amount.div_ceil(2) } else { 0 }",
            "amount.saturating_add(unknown())",
            "amount + monthly_volume",
            "amount",
        ] {
            assert!(lower(body, Grammar::Method).is_err(), "{body}");
        }
    }

    #[test]
    fn rounding_and_saturation_match_rust_across_the_full_input_width() {
        let spec = spec();
        let edge = [
            0,
            1,
            2,
            3,
            9999,
            10000,
            10001,
            u64::MAX / 2,
            u64::MAX - 1,
            u64::MAX,
        ];
        for divisor in [1, 2, 3, 10_000, u64::MAX] {
            let mut sum = lower("amount.saturating_add(monthly_volume)", Grammar::Method).unwrap();
            sum.name = "new_fee".into();
            let ceil = lower(&format!("amount.div_ceil({divisor})"), Grammar::Method).unwrap();
            let model = Model {
                version: 1,
                bindings: vec![ceil, sum],
            };
            let check = |x: u64, y: u64| {
                let args = BTreeMap::from([
                    ("amount".into(), x.to_string()),
                    ("monthly_volume".into(), y.to_string()),
                    ("enterprise".into(), "false".into()),
                ]);
                let result = evaluate(&spec, &model, &args).unwrap();
                assert_eq!(
                    result.outputs["old_fee"],
                    Some(x.div_ceil(divisor).to_string())
                );
                assert_eq!(
                    result.outputs["new_fee"],
                    Some(x.saturating_add(y).to_string())
                );
            };
            for x in edge {
                for y in edge {
                    check(x, y);
                }
            }
            // Use the same input pairs for every divisor so rounding changes
            // can be compared independently of the sample distribution.
            let mut seed = 20261230u64;
            let mut next = || {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                seed
            };
            for _ in 0..2048 {
                check(next(), next());
            }
        }
    }
}
