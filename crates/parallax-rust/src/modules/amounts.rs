//! Specialize only the converter calls present in the pinned unit tests.
//! Decimal primitives are evaluated with the same locked library release.
use super::{
    currency::{local, tail, Flags},
    source::{require, tokens, Module},
    table::{Contract, Row},
    Translation,
};
use rust_decimal::{
    prelude::{FromPrimitive, ToPrimitive},
    Decimal,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, str::FromStr};
use syn::{Expr, ImplItemFn, Stmt};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    currency: String,
    format: String,
    minor: i64,
    text: Option<String>,
    float: Option<f64>,
}

enum Payload {
    Text(String),
    Float(f64),
}

impl Payload {
    // Preserve byte length and both little-endian words. This distinguishes
    // trailing zeroes and punctuation, which a numeric comparison could lose.
    fn encode(&self, back: i64) -> Result<Vec<u64>, String> {
        let (kind, len, lo, hi) = match self {
            Self::Float(x) if x.is_finite() => (2, 8, x.to_bits(), 0),
            Self::Text(text) if text.len() <= 16 && text.is_ascii() => {
                let mut bytes = [0; 16];
                bytes[..text.len()].copy_from_slice(text.as_bytes());
                let bits = u128::from_le_bytes(bytes);
                (1, text.len() as u64, bits as u64, (bits >> 64) as u64)
            }
            _ => return Err("unsupported output representation".into()),
        };
        Ok(vec![
            1,
            kind,
            len,
            lo,
            hi,
            1,
            u64::from_ne_bytes(back.to_ne_bytes()),
        ])
    }

    fn observed(&self, back: i64) -> Value {
        match self {
            Self::Float(x) => {
                json!({"ok":true,"bits":x.to_bits().to_string(),"back":back.to_string()})
            }
            Self::Text(s) => json!({"ok":true,"text":s,"back":back.to_string()}),
        }
    }
}

fn delegates(
    module: &mut Module,
    ty: &str,
    name: &str,
    helper: &str,
    uses_currency: bool,
) -> Result<(), String> {
    let method = module.method(ty, Some("AmountConvertor"), name)?;
    let Expr::MethodCall(call) = tail(&method.block)? else {
        return Err("expected direct converter call".into());
    };
    require(
        tokens(&call.receiver) == "amount"
            && call.method == helper
            && tokens(&call.args) == if uses_currency { "currency" } else { "" },
        "unexpected conversion delegate",
    )
}

fn success(f: &ImplItemFn, locals: usize, expected: &str) -> Result<(), String> {
    let stmts = &f.block.stmts;
    let Some(Stmt::Expr(expr, None)) = stmts.last() else {
        return Err("missing result".into());
    };
    require(
        stmts.len() == locals + 1 && tokens(expr) == expected,
        "unrecognized converter return",
    )
}

fn as_float(module: &mut Module, flags: Flags, minor: i64) -> Result<f64, String> {
    let f = module.method("MinorUnit", None, "to_major_unit_as_f64")?;
    success(f, 3, "Ok (FloatMajorUnit :: new (amount_f64))")?;
    require(tokens(local(f,0,"amount_decimal")?)=="Decimal :: from_i64 (self . 0) . ok_or (ParsingError :: I64ToDecimalConversionFailure) ?" &&
        tokens(local(f,2,"amount_f64")?)=="amount . to_f64 () . ok_or (ParsingError :: FloatToDecimalConversionFailure) ?",
        "unexpected conversion or error propagation")?;
    let value = Decimal::from_i64(minor).ok_or("decimal conversion failed")?;
    value
        .checked_div(Decimal::from(flags.scale(f, true)?))
        .and_then(|x| x.to_f64())
        .ok_or_else(|| "float conversion failed".into())
}

fn as_text(module: &mut Module, flags: Flags, amount: f64) -> Result<String, String> {
    let f = module.method("MinorUnit", None, "to_major_unit_as_string")?;
    success(f, 2, "Ok (StringMajorUnit :: new (amount_string))")?;
    require(
        tokens(local(f, 0, "amount_f64")?) == "self . to_major_unit_as_f64 (currency) ?",
        "unexpected string input",
    )?;
    let selected = flags.branch(local(f, 1, "amount_string")?)?;
    if tokens(selected) == "amount_f64 . 0 . to_string ()" {
        return Ok(amount.to_string());
    }
    let Expr::Macro(m) = selected else {
        return Err("unsupported formatting".into());
    };
    require(
        m.mac.path.is_ident("format"),
        "unsupported formatting macro",
    )?;
    match tokens(&m.mac.tokens).as_str() {
        r#""{:.2}" , amount_f64 . 0"# => Ok(format!("{amount:.2}")),
        r#""{:.3}" , amount_f64 . 0"# => Ok(format!("{amount:.3}")),
        _ => Err("unsupported decimal format".into()),
    }
}

fn reverse(
    module: &mut Module,
    flags: Flags,
    ty: &str,
    converted: &Payload,
) -> Result<i64, String> {
    let f = module.method(ty, None, "to_minor_unit_as_i64")?;
    let minor = ty == "StringMinorUnit";
    let index = usize::from(minor);
    let initializer = local(f, index, "amount_decimal")?;
    let decimal = match converted {
        Payload::Float(value) => {
            require(tokens(initializer)=="Decimal :: from_f64 (self . 0) . ok_or (ParsingError :: FloatToDecimalConversionFailure) ?","unexpected floating conversion")?;
            Decimal::from_f64(*value).ok_or("decimal conversion failed")?
        }
        Payload::Text(value) => {
            if minor {
                require(
                    tokens(local(f, 0, "amount_string")?) == "& self . 0",
                    "unexpected source string",
                )?;
            }
            // The map_err closure is not evaluated on these accepted strings.
            // If parsing fails, there is no verified successful conversion.
            let Expr::Try(op) = initializer else {
                return Err("missing error propagation".into());
            };
            let Expr::MethodCall(map) = op.expr.as_ref() else {
                return Err("expected map_err".into());
            };
            let argument = if minor { "amount_string" } else { "& self . 0" };
            require(
                map.method == "map_err"
                    && map.args.len() == 1
                    && tokens(&map.receiver) == format!("Decimal :: from_str ({argument})"),
                "unexpected string conversion",
            )?;
            Decimal::from_str(value).map_err(|_| "decimal parse failed")?
        }
    };
    let (input, value) = if minor {
        ("amount_decimal", decimal)
    } else {
        (
            "amount",
            decimal
                .checked_mul(Decimal::from(flags.scale(f, false)?))
                .ok_or("scale overflow")?,
        )
    };
    require(
        tokens(local(f, 2, "amount_i64")?)
            == format!(
                "{input} . to_i64 () . ok_or (ParsingError :: DecimalToI64ConversionFailure) ?"
            ),
        "unexpected integer conversion",
    )?;
    success(f, 3, "Ok (MinorUnit :: new (amount_i64))")?;
    value
        .to_i64()
        .ok_or_else(|| "integer conversion failed".into())
}

fn run(
    module: &mut Module,
    flags: Flags,
    format: &str,
    minor: i64,
) -> Result<(Payload, i64), String> {
    let (adapter, ty, inner, helper) = match format {
        "major_float" => (
            "FloatMajorUnitForConnector",
            "FloatMajorUnit",
            "f64",
            "to_major_unit_as_f64",
        ),
        "major_string" => (
            "StringMajorUnitForConnector",
            "StringMajorUnit",
            "String",
            "to_major_unit_as_string",
        ),
        "minor_string" => (
            "StringMinorUnitForConnector",
            "StringMinorUnit",
            "String",
            "to_minor_unit_as_string",
        ),
        _ => return Err("unsupported conversion".into()),
    };
    module.wrapper(ty, inner)?;
    let ctor = module.method(ty, None, "new")?;
    require(
        tokens(tail(&ctor.block)?) == "Self (value)",
        "non-identity constructor",
    )?;
    module.associated_output(adapter, ty)?;
    delegates(module, adapter, "convert", helper, format != "minor_string")?;
    delegates(
        module,
        adapter,
        "convert_back",
        "to_minor_unit_as_i64",
        format != "minor_string",
    )?;
    let payload = match format {
        "minor_string" => {
            let f = module.method("MinorUnit", None, helper)?;
            success(
                f,
                0,
                "Ok (StringMinorUnit :: new (self . 0 . to_string ()))",
            )?;
            Payload::Text(minor.to_string())
        }
        "major_string" => {
            let amount = as_float(module, flags, minor)?;
            Payload::Text(as_text(module, flags, amount)?)
        }
        _ => Payload::Float(as_float(module, flags, minor)?),
    };
    let back = reverse(module, flags, ty, &payload)?;
    Ok((payload, back))
}

pub(super) fn lower(module: &mut Module, enums: &mut Module) -> Result<Translation, String> {
    module.wrapper("MinorUnit", "i64")?;
    require(
        tokens(tail(&module.method("MinorUnit", None, "new")?.block)?) == "Self (value)",
        "unsupported amount constructor",
    )?;
    // Native observations use accessors for private fields. Reject any
    // transformation there before relating the observations to model values.
    for (ty, method, projection) in [
        ("MinorUnit", "get_amount_as_i64", "self . 0"),
        ("FloatMajorUnit", "get_amount_as_f64", "self . 0"),
        (
            "StringMajorUnit",
            "get_amount_as_string",
            "self . 0 . clone ()",
        ),
    ] {
        require(
            tokens(tail(&module.method(ty, None, method)?.block)?) == projection,
            "unsupported payload projection",
        )?;
    }
    let display = module.method("StringMinorUnit", Some("Display"), "fmt")?;
    require(
        tokens(tail(&display.block)?) == r#"write ! (f , "{}" , self . 0)"#,
        "unsupported string display",
    )?;
    let mut flags = BTreeMap::new();
    for code in ["USD", "BHD", "JPY"] {
        flags.insert(code, Flags::read(enums, code)?);
    }
    let cases: Contract<Case> = serde_json::from_slice(include_bytes!(
        "../../../../examples/module-contracts/amounts.json"
    ))
    .map_err(|e| e.to_string())?;
    cases.lower(
        "seven published conversion cases only",
        &[
            "forward_ok",
            "tag",
            "length",
            "low",
            "high",
            "back_ok",
            "back_bits",
        ],
        7,
        |case| {
            let class = flags
                .get(case.currency.as_str())
                .ok_or("unreviewed currency")?;
            let (computed, back) = run(module, *class, &case.format, case.minor)?;
            let expected = match (case.text, case.float) {
                (Some(text), None) => Payload::Text(text),
                (None, Some(value)) => Payload::Float(value),
                _ => return Err("ambiguous expected output".into()),
            };
            Ok(Row {
                id: case.id,
                computed: computed.encode(back)?,
                expected: expected.encode(case.minor)?,
                observed: computed.observed(back),
            })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn byte_packing_preserves_length_type_and_low_order_digits() {
        let first = Payload::Text("123456789.00".into()).encode(1).unwrap();
        let second = Payload::Text("123456789.01".into()).encode(1).unwrap();
        assert_ne!(first, second);
        assert_eq!(first[3], second[3]);
        assert_ne!(first[4], second[4]);
        assert_ne!(
            Payload::Text("12".into()).encode(1).unwrap(),
            Payload::Text("12\0".into()).encode(1).unwrap()
        );
        assert!(Payload::Text("0".repeat(17)).encode(1).is_err());
        assert!(Payload::Float(f64::INFINITY).encode(1).is_err());
        assert_ne!(
            Payload::Float(0.0).encode(1).unwrap(),
            Payload::Float(-0.0).encode(1).unwrap()
        );
    }
}
