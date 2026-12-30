//! Only complete syntax checked by the fallible parser reaches this harness.
use super::{parse::Unit, Value};
use crate::compiler::{observe_results, ResultBuild};
use std::fmt::Write;

pub(crate) struct Harness(String);

impl Harness {
    pub(crate) fn into_source(self) -> String {
        self.0
    }
}

fn module(source: &mut String, side: &str, unit: &Unit, count: usize) {
    let a = &unit.api;
    let scalar = if a.signed { "i64" } else { "u64" };
    let wrapper = &a.wrapper;
    let call = match &a.interface {
        Some(t) => format!("<{wrapper} as {t}>"),
        None => wrapper.clone(),
    };
    // The bridge lives alongside the type so that a private field stays
    // private. The cast is a bijection between bits and the signed domain.
    let result_type = if a.errors.is_some() {
        "(bool,u64,u64)"
    } else {
        "(bool,u64)"
    };
    writeln!(
        source,
        "mod {side} {{ {}\npub fn __parallax_call(__parallax_args: [u64;{count}]) -> {result_type} {{",
        unit.tokens
    )
    .unwrap();
    write!(source, "match {call}::{}(", a.method).unwrap();
    for i in 0..count {
        let borrow = if a.borrowed && i == 0 { "&" } else { "" };
        write!(
            source,
            "{borrow}{wrapper}(__parallax_args[{i}] as {scalar}),"
        )
        .unwrap();
    }
    if a.errors.is_some() {
        source.push_str(") { Ok(__parallax_value) => (true,__parallax_value.0 as u64,0), Err(__parallax_error) => (false,0,__parallax_error as u64) } } }\n");
    } else {
        source.push_str(") { Ok(__parallax_value) => (true,__parallax_value.0 as u64), Err(()) => (false,0) } } }\n");
    }
}

pub(super) async fn observe(
    units: &[Unit; 2],
    inputs: &[Vec<u64>],
    contract: Option<&super::Contract>,
) -> Result<(ResultBuild, Vec<[Value; 2]>), String> {
    let count = inputs.first().ok_or("empty native replay")?.len();
    let mut source = String::new();
    for (side, unit) in ["base", "candidate"].into_iter().zip(units) {
        module(&mut source, side, unit, count);
    }
    // Only typed u64 arrays are interpolated. Neither paths, spec labels nor
    // strings recovered from a solver or report can become executable tokens.
    source.push_str("fn main() {\n");
    let typed = units[0].api.errors.is_some();
    for input in inputs {
        if typed {
            writeln!(source,r#"let a=base::__parallax_call({input:?}); let b=candidate::__parallax_call({input:?}); println!("{{}} {{}} {{}} {{}} {{}} {{}}",a.0,a.1,a.2,b.0,b.1,b.2);"#).unwrap();
        } else {
            writeln!(source,"let a=base::__parallax_call({input:?}); let b=candidate::__parallax_call({input:?}); println!(\"{{}} {{}} {{}} {{}}\",a.0,a.1,b.0,b.1);").unwrap();
        }
    }
    source.push_str("}\n");
    let (build, stdout) = observe_results(Harness(source), contract).await?;
    let mut observations = Vec::new();
    for line in stdout.lines() {
        let mut fields = line.split(' ');
        let mut value = || -> Result<Value, String> {
            let ok = fields
                .next()
                .and_then(|s| s.parse().ok())
                .ok_or("invalid compiled tag")?;
            let bits = fields
                .next()
                .and_then(|s| s.parse().ok())
                .ok_or("invalid compiled payload")?;
            let error = if typed {
                Some(
                    fields
                        .next()
                        .and_then(|s| s.parse().ok())
                        .ok_or("invalid compiled error code")?,
                )
            } else {
                None
            };
            Ok(Value { ok, bits, error })
        };
        observations.push([value()?, value()?]);
        if fields.next().is_some() {
            return Err("unexpected compiled fields".into());
        }
    }
    if observations.len() != inputs.len() {
        return Err("unexpected compiled sample count".into());
    }
    Ok((build, observations))
}
