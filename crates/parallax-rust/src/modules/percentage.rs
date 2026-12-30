//! Specialize the const-generic percentage constructor on its published direct
//! calls. Preserve the error discriminant separately from the binary64 payload.
pub(super) mod map;
pub(super) mod rule;
use super::{
    currency::{local, tail},
    source::{require, tokens, Module},
    table::{Contract, Row},
    Translation,
};
use serde::Deserialize;
use serde_json::json;
use syn::{Expr, Item, Lit, RangeLimits, Stmt};

const TY: &str = "Percentage < PRECISION >";
const INVALID: &str = "InvalidPercentageValue";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    raw: String,
    precision: u8,
    float: Option<f64>,
    error: Option<String>,
}

struct Parser {
    min: f64,
    max: f64,
    separator: char,
    trim: char,
}

fn number(expr: &Expr) -> Result<f64, String> {
    if let Expr::Lit(v) = expr {
        if let Lit::Float(n) = &v.lit {
            return n.base10_parse().map_err(|_| "invalid range bound".into());
        }
    }
    Err("expected a floating-point bound".into())
}

fn range(expr: &Expr) -> Result<(f64, f64), String> {
    let Expr::MethodCall(call) = expr else {
        return Err("expected range membership".into());
    };
    require(
        call.method == "contains" && tokens(&call.args) == "& value",
        "unsupported range check",
    )?;
    let Expr::Paren(p) = call.receiver.as_ref() else {
        return Err("expected a parenthesized range".into());
    };
    let Expr::Range(bounds) = p.expr.as_ref() else {
        return Err("missing range".into());
    };
    require(
        matches!(bounds.limits, RangeLimits::Closed(_)),
        "expected inclusive bounds",
    )?;
    Ok((
        number(bounds.start.as_deref().ok_or("missing lower bound")?)?,
        number(bounds.end.as_deref().ok_or("missing upper bound")?)?,
    ))
}

fn char_arg(expr: &Expr, method: &str, receiver: &str) -> Result<char, String> {
    let Expr::MethodCall(call) = expr else {
        return Err("expected a string operation".into());
    };
    require(
        call.method == method && tokens(&call.receiver) == receiver && call.args.len() == 1,
        "unexpected string operation",
    )?;
    if let Expr::Lit(lit) = &call.args[0] {
        if let Lit::Char(c) = &lit.lit {
            return Ok(c.value());
        }
    }
    Err("expected a literal character".into())
}

fn precision(expr: &Expr) -> Result<(char, char), String> {
    let Expr::If(branch) = expr else {
        return Err("missing conditional precision check".into());
    };
    let separator = char_arg(&branch.cond, "contains", "value")?;
    require(
        branch
            .else_branch
            .as_ref()
            .is_some_and(|(_, e)| tokens(e) == "{ true }"),
        "unknown integer precision rule",
    )?;
    let Expr::Match(m) = tail(&branch.then_branch)? else {
        return Err("missing fractional part".into());
    };
    let Expr::MethodCall(last) = m.expr.as_ref() else {
        return Err("missing split iterator".into());
    };
    require(
        last.method == "next_back"
            && last.args.is_empty()
            && char_arg(&last.receiver, "split", "value")? == separator,
        "precision separator differs",
    )?;
    let [some, none] = m.arms.as_slice() else {
        return Err("unsupported match coverage".into());
    };
    require(
        tokens(&some.pat) == "Some (decimal_part)"
            && tokens(&none.pat) == "None"
            && some.guard.is_none()
            && none.guard.is_none()
            && tokens(&none.body) == "false",
        "unexpected precision match",
    )?;
    let Expr::Block(block) = some.body.as_ref() else {
        return Err("unexpected precision body".into());
    };
    let Expr::Binary(test) = tail(&block.block)? else {
        return Err("missing precision bound".into());
    };
    require(
        matches!(test.op, syn::BinOp::Le(_))
            && tokens(&test.right) == "< u8 as Into < usize > > :: into (PRECISION)",
        "unsupported precision bound",
    )?;
    let Expr::MethodCall(len) = test.left.as_ref() else {
        return Err("expected byte length".into());
    };
    require(
        len.method == "len" && len.args.is_empty(),
        "expected byte length",
    )?;
    let trim = char_arg(&len.receiver, "trim_end_matches", "decimal_part")?;
    Ok((separator, trim))
}

fn validate_result(module: &mut Module, errors: &Module) -> Result<(), String> {
    let alias=errors.file.items.iter().any(|item|matches!(item,
        Item::Type(t) if t.ident=="CustomResult" && tokens(&t.ty)=="error_stack :: Result < T , E >"));
    let error=errors.file.items.iter().any(|item|matches!(item,
        Item::Enum(e) if e.ident=="PercentageError" && e.variants.iter().any(|v|v.ident==INVALID && matches!(v.fields,syn::Fields::Unit))));
    require(alias && error, "unsupported error type or alias")?;
    let constructor = module.method(TY, None, "from_string")?;
    require(
        tokens(&constructor.sig.output) == "-> CustomResult < Self , PercentageError >",
        "unsupported result alias",
    )?;
    let Expr::If(branch) = tail(&constructor.block)? else {
        return Err("missing validation".into());
    };
    require(
        tokens(&branch.cond) == "Self :: is_valid_string_value (& value) ?",
        "expected propagated validation",
    )?;
    let Expr::Call(ok) = tail(&branch.then_branch)? else {
        return Err("missing Ok arm".into());
    };
    require(
        tokens(&ok.func) == "Ok" && ok.args.len() == 1,
        "unexpected success constructor",
    )?;
    let Expr::Struct(value) = &ok.args[0] else {
        return Err("missing percentage value".into());
    };
    require(value.path.is_ident("Self") && value.fields.len()==1 && value.rest.is_none() &&
        tokens(&value.fields[0].member)=="percentage" &&
        tokens(&value.fields[0].expr)=="value . parse :: < f64 > () . change_context (PercentageError :: InvalidPercentageValue) ?",
        "unexpected percentage payload")?;
    let (_, otherwise) = branch.else_branch.as_ref().ok_or("missing failure arm")?;
    require(tokens(otherwise)=="{ Err (report ! (PercentageError :: InvalidPercentageValue)) . attach_printable (get_invalid_percentage_error_message (PRECISION)) }",
        "unexpected failure mapping")?;
    let getter = module.method(TY, None, "get_percentage")?;
    require(
        tokens(tail(&getter.block)?) == "self . percentage",
        "non-identity percentage accessor",
    )?;
    let validate = module.method(TY, None, "is_valid_string_value")?;
    require(
        tokens(local(validate, 0, "float_value")?) == "Self :: is_valid_float_string (value) ?"
            && matches!(validate.block.stmts.as_slice(),[_,Stmt::Expr(test,None)] if tokens(test)=="Ok (Self :: is_valid_range (float_value) && Self :: is_valid_precision_length (value))"),
        "unexpected validation order",
    )?;
    let parse = module.method(TY, None, "is_valid_float_string")?;
    require(tokens(tail(&parse.block)?)=="value . parse :: < f64 > () . change_context (PercentageError :: InvalidPercentageValue)",
        "unsupported float parser")
}

impl Parser {
    fn read(module: &mut Module, errors: &Module) -> Result<Self, String> {
        validate_result(module, errors)?;
        let (min, max) = range(tail(&module.method(TY, None, "is_valid_range")?.block)?)?;
        let (separator, trim) = precision(tail(
            &module.method(TY, None, "is_valid_precision_length")?.block,
        )?)?;
        Ok(Self {
            min,
            max,
            separator,
            trim,
        })
    }

    fn evaluate(&self, raw: &str, precision: u8) -> Result<f64, ()> {
        // Preserve the original bytes for the precision predicate. Formatting
        // the parsed number first could change its trailing zeros or length.
        let value = raw.parse::<f64>().map_err(|_| ())?;
        if !(self.min..=self.max).contains(&value) {
            return Err(());
        }
        if raw.contains(self.separator) {
            let fraction = raw.split(self.separator).next_back().ok_or(())?;
            if fraction.trim_end_matches(self.trim).len() > usize::from(precision) {
                return Err(());
            }
        }
        Ok(value)
    }
}

fn encode(value: Result<f64, ()>) -> Vec<u64> {
    match value {
        Ok(v) => vec![1, v.to_bits(), 0],
        Err(()) => vec![0, 0, 1],
    }
}

pub(super) fn lower(module: &mut Module, errors: &Module) -> Result<Translation, String> {
    let parser = Parser::read(module, errors)?;
    let cases: Contract<Case> = serde_json::from_slice(include_bytes!(
        "../../../../examples/module-contracts/percentage.json"
    ))
    .map_err(|e| e.to_string())?;
    cases.lower(
        "ten direct percentage constructor examples only",
        &["ok", "bits", "invalid_percentage"],
        10,
        |case| {
            let expected = match (case.float, case.error.as_deref()) {
                (Some(v), None) if v.is_finite() => Ok(v),
                (None, Some(INVALID)) => Err(()),
                _ => return Err("unrecognized expected percentage".into()),
            };
            let value = parser.evaluate(&case.raw, case.precision);
            let observed = match value {
                Ok(v) => json!({"ok":true,"bits":v.to_bits().to_string()}),
                Err(()) => json!({"ok":false,"error":INVALID}),
            };
            Ok(Row {
                id: case.id,
                expected: encode(expected),
                computed: encode(value),
                observed,
            })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_exclusive_or_nonliteral_bounds() {
        let good: Expr = syn::parse_quote!((0.0..=100.0).contains(&value));
        let open: Expr = syn::parse_quote!((0.0..100.0).contains(&value));
        let changed: Expr = syn::parse_quote!((lower..=100.0).contains(&value));
        assert_eq!(range(&good).unwrap(), (0., 100.));
        assert!(range(&open).is_err() && range(&changed).is_err());
    }
    #[test]
    fn preserve_success_bits_and_distinguish_error_from_zero() {
        let p = Parser {
            min: 0.,
            max: 100.,
            separator: '.',
            trim: '0',
        };
        assert_eq!(p.evaluate("2.20000", 2), Ok(2.2));
        assert_eq!(p.evaluate("2.0", 0), Ok(2.));
        for input in ["-0.01ed", "-0.01", "100.01", "2.221"] {
            assert!(p.evaluate(input, 2).is_err());
        }
        assert_ne!(encode(Ok(0.)), encode(Err(())));
    }
}
