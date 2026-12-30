//! The signed payload is opaque. A bit-pattern encoding is valid only while
//! no signed arithmetic, ordering, conversion or truncation is admitted.
use super::{
    source::{require, tokens, Module},
    Translation,
};
use parallax_engine::ir::{Binding, Expr, Model};
use serde_json::json;
use syn::{Expr as Rust, ImplItemFn, Stmt};

fn tail(method: &ImplItemFn) -> Result<&Rust, String> {
    match method.block.stmts.as_slice() {
        [Stmt::Expr(expr, None)] => Ok(expr),
        _ => Err("expected a single tail expression".into()),
    }
}

fn direct(method: &ImplItemFn, constructor: &str, arg: &str) -> Result<(), String> {
    let Rust::Call(call) = tail(method)? else {
        return Err("expected a direct constructor".into());
    };
    require(
        tokens(&call.func) == constructor && call.args.len() == 1 && tokens(&call.args[0]) == arg,
        "expected a constructor preserving its sole input",
    )
}

fn arm(
    module: &mut Module,
    method: &str,
    input: &str,
    ok: &str,
    bits: &str,
) -> Result<[Binding; 2], String> {
    let f = module.method("MinorUnitForConnector", Some("AmountConvertor"), method)?;
    let output = if method == "convert" {
        "Self :: Output"
    } else {
        "MinorUnit"
    };
    require(
        tokens(&f.sig.inputs) == "& self , amount : MinorUnit , _currency : enums :: Currency ,"
            && tokens(&f.sig.output)
                == format!("-> Result < {output} , error_stack :: Report < ParsingError > >"),
        "unsupported identity method signature",
    )?;
    direct(f, "Ok", "amount")?;
    // The Ok constructor supplies the discriminant. Use the argument's
    // existing bits without reconstructing an integer from a sample.
    Ok([
        Binding {
            name: ok.into(),
            value: Expr::Bool(true),
        },
        Binding {
            name: bits.into(),
            value: Expr::Ref(input.into()),
        },
    ])
}

pub(super) fn lower(module: &mut Module) -> Result<Translation, String> {
    module.wrapper("MinorUnit", "i64")?;
    let constructor = module.method("MinorUnit", None, "new")?;
    require(
        tokens(&constructor.sig.inputs) == "value : i64"
            && tokens(&constructor.sig.output) == "-> Self",
        "unsupported constructor signature",
    )?;
    direct(constructor, "Self", "value")?;
    let getter = module.method("MinorUnit", None, "get_amount_as_i64")?;
    require(
        tokens(&getter.sig.inputs) == "self"
            && tokens(&getter.sig.output) == "-> i64"
            && tokens(tail(getter)?) == "self . 0",
        "unsupported accessor",
    )?;
    module.associated_output("MinorUnitForConnector", "MinorUnit")?;
    let mut bindings = vec![Binding {
        name: "created".into(),
        value: Expr::Ref("bits".into()),
    }];
    bindings.extend(arm(
        module,
        "convert",
        "created",
        "forward_ok",
        "forward_bits",
    )?);
    bindings.extend(arm(
        module,
        "convert_back",
        "forward_bits",
        "back_ok",
        "back_bits",
    )?);
    let spec = include_bytes!("../../../../examples/module-contracts/identity.json");
    let model = Model {
        version: 1,
        bindings,
    };
    let point = parallax_engine::eval::evaluate(
        &serde_json::from_slice(spec).map_err(|e| e.to_string())?,
        &model,
        &[("bits".into(), "999999999".into())].into(),
    )
    .map_err(|e| e.to_string())?;
    let value = |name: &str| point.outputs[name].as_deref().ok_or("undefined identity");
    let native = json!({"ok":value("forward_ok")?=="true" && value("back_ok")?=="true",
        "created":value("created")?,"forward":value("forward_bits")?,"back":value("back_bits")?});
    Ok(Translation {
        spec: spec.to_vec(),
        model,
        native,
        domain: "all i64 bit patterns, currency and receiver unused",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    // A syntax-only fixture exercises the grammar below the independent
    // inventory check. It is never executed as Rust.
    const SHAPE: &str = r#"
        pub struct MinorUnit(i64);
        impl MinorUnit {
            pub fn new(value:i64)->Self {Self(value)}
            pub fn get_amount_as_i64(self)->i64 {self.0}
        }
        impl AmountConvertor for MinorUnitForConnector {
            type Output=MinorUnit;
            fn convert(&self,amount:MinorUnit,_currency:enums::Currency,)->Result<Self::Output,error_stack::Report<ParsingError>>{Ok(amount)}
            fn convert_back(&self,amount:MinorUnit,_currency:enums::Currency,)->Result<MinorUnit,error_stack::Report<ParsingError>>{Ok(amount)}
        }
    "#;

    #[test]
    fn reject_ambiguous_resolution_changed_payloads_or_unexpected_arms() {
        for (from, to) in [
            ("MinorUnit(i64)", "MinorUnit(u64)"),
            ("Self(value)", "Self(1)"),
            ("self.0", "self.0 as u64"),
            ("Ok(amount)", "Err(ignored)"),
            ("Ok(amount)", "Ok(MinorUnit(0))"),
            ("Ok(amount)", "other(); Ok(amount)"),
            ("type Output=MinorUnit", "type Output=Other"),
            ("impl AmountConvertor", "impl Other"),
            ("&self,amount", "&mut self,amount"),
            ("fn convert_back", "fn convert"),
        ] {
            let changed = SHAPE.replacen(from, to, 1);
            assert_ne!(changed, SHAPE);
            let mut module = Module::parse(changed.as_bytes()).unwrap();
            assert!(lower(&mut module).is_err(), "{to}");
        }
    }

    #[tokio::test]
    async fn identity_is_proved_over_the_whole_bit_pattern_domain() {
        let mut module = Module::parse(SHAPE.as_bytes()).unwrap();
        let translation = lower(&mut module).unwrap();
        assert_eq!(module.sites.len(), 4);
        let model = serde_json::to_vec(&translation.model).unwrap();
        let result = parallax_engine::verify::verify(&translation.spec, &model, 5000)
            .await
            .unwrap();
        assert_eq!(result.exit_code, 0);
        assert_eq!(result.results.len(), 3);
        let spec = serde_json::from_slice(&translation.spec).unwrap();
        let eval = parallax_engine::eval::Evaluator::new(&spec, &translation.model).unwrap();
        for bits in [0, 1, i64::MAX as u64, 1 << 63, u64::MAX] {
            let row = eval.ordered(&[bits.to_string()]).unwrap();
            assert_eq!(row.outputs["back_bits"], Some(bits.to_string()));
        }
    }
}
