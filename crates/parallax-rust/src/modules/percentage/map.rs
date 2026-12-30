//! Single-entry numeric maps only. The contract assumes successful library
//! map reads and a deterministic string representation of the numeric value.
use super::{Module, Parser, Translation};
use crate::modules::{
    currency::tail,
    source::{require, tokens},
};
use parallax_engine::{
    eval::Evaluator,
    ir::{Binding, Expr, Model},
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use syn::{Expr as Rust, Stmt};

const SPEC: &[u8] = include_bytes!("../../../../../examples/module-contracts/percentage-json.json");

fn check_visitor(source: &mut Module) -> Result<(), String> {
    let entry = source.method(
        "Percentage < PRECISION >",
        Some("Deserialize < 'de >"),
        "deserialize",
    )?;
    require(
        tokens(tail(&entry.block)?)
            == "data . deserialize_map (PercentageVisitor :: < PRECISION > { })",
        "unexpected deserialization entry",
    )?;
    let visitor = source.method(
        "PercentageVisitor < PRECISION >",
        Some("Visitor < 'de >"),
        "visit_map",
    )?;
    let [start, Stmt::Expr(Rust::While(scan), None), Stmt::Expr(Rust::If(found), None)] =
        visitor.block.stmts.as_slice()
    else {
        return Err("unexpected field collection".into());
    };
    require(
        tokens(start) == "let mut percentage_value = None ;"
            && tokens(&scan.cond) == "let Some (key) = map . next_key :: < String > () ?",
        "unexpected key reader",
    )?;
    let Rust::If(select) = tail(&scan.body)? else {
        return Err("expected a key selection".into());
    };
    require(
        tokens(&select.cond) == r#"key . eq ("percentage")"#,
        "unknown map key",
    )?;
    // The option starts empty and the domain contains exactly one entry.
    // The duplicate-key arm cannot run. Check the remaining assignment exactly.
    let [Stmt::Expr(Rust::If(duplicate), None), store] = select.then_branch.stmts.as_slice() else {
        return Err("unsupported key handling".into());
    };
    require(
        tokens(&duplicate.cond) == "percentage_value . is_some ()"
            && duplicate.else_branch.is_none()
            && tokens(store)
                == "percentage_value = Some (map . next_value :: < serde_json :: Value > () ?) ;",
        "unsupported map value reader",
    )?;
    let (_, skip) = select
        .else_branch
        .as_ref()
        .ok_or("missing nonmatching branch")?;
    require(
        tokens(skip) == "{ let _ : serde :: de :: IgnoredAny = map . next_value () ? ; }",
        "unsupported unknown field behavior",
    )?;
    require(
        tokens(&found.cond) == "let Some (value) = percentage_value",
        "unsupported map decision",
    )?;
    let [convert, Stmt::Expr(Rust::Call(ok), None)] = found.then_branch.stmts.as_slice() else {
        return Err("unexpected deserialization result".into());
    };
    require(
        tokens(convert) == "let string_value = value . to_string () ;"
            && tokens(&ok.func) == "Ok"
            && ok.args.len() == 1,
        "unrecognized value normalization",
    )?;
    let Rust::Try(value) = &ok.args[0] else {
        return Err("missing constructor propagation".into());
    };
    let Rust::MethodCall(map) = value.expr.as_ref() else {
        return Err("expected error mapper".into());
    };
    require(
        tokens(&map.receiver) == "Percentage :: from_string (string_value . clone ())"
            && map.method == "map_err"
            && map.args.len() == 1,
        "unrecognized constructor or error mapping",
    )?;
    let Rust::Closure(c) = &map.args[0] else {
        return Err("expected error closure".into());
    };
    let Rust::Block(block) = c.body.as_ref() else {
        return Err("expected error block".into());
    };
    let Rust::Call(error) = tail(&block.block)? else {
        return Err("missing error category".into());
    };
    require(
        tokens(&error.func) == "serde :: de :: Error :: invalid_value",
        "unrecognized invalid-value category",
    )?;
    let (_, absent) = found
        .else_branch
        .as_ref()
        .ok_or("missing absent-key result")?;
    require(
        tokens(absent) == r#"{ Err (serde :: de :: Error :: missing_field ("percentage")) }"#,
        "unrecognized missing-field category",
    )
}

fn symbolic(parser: &Parser) -> Result<Model, String> {
    let mut model = parser.symbolic()?;
    // The visitor only attempts construction for its designated key. Missing
    // field and invalid value must remain distinct, including on parse errors.
    for tag in ["ok", "invalid"] {
        let binding = model
            .bindings
            .iter_mut()
            .find(|b| b.name == tag)
            .ok_or("missing constructor output")?;
        binding.value = Expr::If(
            Box::new(Expr::Ref("present".into())),
            Box::new(binding.value.clone()),
            Box::new(Expr::Bool(false)),
        );
    }
    model.bindings.push(Binding {
        name: "missing".into(),
        value: Expr::Not(Box::new(Expr::Ref("present".into()))),
    });
    Ok(model)
}

#[derive(Default)]
struct Samples {
    counts: [usize; 3],
    digest: Sha256,
}

impl Samples {
    fn observe(
        &mut self,
        eval: &Evaluator<'_>,
        key: &str,
        number: &str,
        precision: u8,
    ) -> Result<(), String> {
        let value: Value = serde_json::from_str(number).map_err(|_| "expected JSON number")?;
        require(value.is_number(), "unsupported value type")?;
        let text = value.to_string();
        let number = text.parse::<f64>();
        let fraction = text
            .rsplit_once('.')
            .map(|(_, tail)| tail.trim_end_matches('0'));
        let result = eval.ordered(&[
            number.is_ok().to_string(),
            number.map_or(0, f64::to_bits).to_string(),
            fraction.is_some().to_string(),
            fraction.map_or(0, str::len).to_string(),
            precision.to_string(),
            (key == "percentage").to_string(),
        ])?;
        let read = |field: &str| result.outputs[field].as_deref();
        let tag = match (read("ok"), read("invalid"), read("missing")) {
            (Some("true"), Some("false"), Some("false")) => 1_u8,
            (Some("false"), Some("true"), Some("false")) => 2,
            (Some("false"), Some("false"), Some("true")) => 3,
            _ => return Err("indeterminate visitor result".into()),
        };
        let bits = read("value_bits")
            .ok_or("missing bits")?
            .parse::<u64>()
            .map_err(|_| "invalid bits")?;
        self.counts[usize::from(tag - 1)] += 1;
        self.digest.update([tag]);
        self.digest.update(bits.to_le_bytes());
        Ok(())
    }
}

fn published(eval: &Evaluator<'_>) -> Result<Value, String> {
    let mut samples = Samples::default();
    // Unpadded fractional strings preserve the upstream test order, including
    // repeated numeric values. The last iteration is exactly 100.0.
    for index in 0..=10000 {
        samples.observe(
            eval,
            "percentage",
            &format!("{}.{}", index / 100, index % 100),
            2,
        )?;
    }
    for (key, raw, p) in [
        ("percentage", "18.7", 2),
        ("percentage", "12.0", 0),
        ("percentage", "12.4", 0),
        ("percentage", "123.42", 2),
        ("percent", "22.0", 2),
    ] {
        samples.observe(eval, key, raw, p)?;
    }
    let [success, invalid, missing] = samples.counts;
    Ok(
        json!({"count":success+invalid+missing,"success":success,"invalid":invalid,"missing":missing,
        "sha256":format!("{:x}",samples.digest.finalize())}),
    )
}

pub(in crate::modules) fn lower(
    module: &mut Module,
    errors: &Module,
) -> Result<Translation, String> {
    check_visitor(module)?;
    let model = symbolic(&Parser::read(module, errors)?)?;
    let spec = serde_json::from_slice(SPEC).map_err(|e| e.to_string())?;
    let eval = Evaluator::new(&spec, &model)?;
    let native = published(&eval)?;
    Ok(Translation{spec:SPEC.to_vec(),model,native,
        domain:"one well-formed numeric map entry, normalized parse summaries and u8 precision. Error categories only"})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn map_statuses_and_all_published_results_are_accounted_for() {
        let parser = Parser {
            min: 0.0,
            max: 100.0,
            separator: '.',
            trim: '0',
        };
        let model = symbolic(&parser).unwrap();
        let checked =
            parallax_engine::verify::verify(SPEC, &serde_json::to_vec(&model).unwrap(), 5000)
                .await
                .unwrap();
        assert_eq!(checked.exit_code, 0);
        assert_eq!(checked.results.len(), 4);
        let spec = serde_json::from_slice(SPEC).unwrap();
        let eval = Evaluator::new(&spec, &model).unwrap();
        let rows = published(&eval).unwrap();
        assert_eq!(rows["success"], 10003);
        assert_eq!(rows["invalid"], 2);
        assert_eq!(rows["missing"], 1);
        assert_eq!(
            rows["sha256"],
            "75148ca2020abff0b42993ddeb6152606140b9d3d42247631ceb8d9751017da9"
        );
    }
}
