//! Propose an interface for a refactor. Signature extraction is a hint only.
//! The full selected grammar must independently accept the same source.
use super::Pair;
use crate::parse::{location, name, tokens, translate};
use parallax_engine::{
    eval::Evaluator,
    ir::{Binding, Expr, Field, Model, Requirement, Specification, Type},
};
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use syn::{
    parse::{ParseStream, Parser},
    Token,
};

/// No method body can approve a requirement. These drafts express only
/// equality and deliberately make no claim about intended business changes.
pub struct Starter {
    pub kind: &'static str,
    pub symbol: String,
    pub spec: Specification,
}

fn field(name: &str, ty: Type) -> Field {
    Field {
        name: name.into(),
        ty,
    }
}

fn arguments(input: ParseStream, method: bool) -> syn::Result<Vec<Field>> {
    let mut fields = Vec::new();
    if method {
        input.parse::<Option<Token![&]>>()?;
        input.parse::<Token![self]>()?;
        fields.push(field("receiver", Type::U64));
        if !input.is_empty() {
            input.parse::<Token![,]>()?;
        }
    }
    while !input.is_empty() {
        if fields.len() >= 16 {
            return Err(input.error("at most 16 inputs"));
        }
        let id = name(input)?.to_string();
        input.parse::<Token![:]>()?;
        if method {
            if input.peek(Token![Self]) {
                input.parse::<Token![Self]>()?;
            } else {
                name(input)?;
            }
            fields.push(field(&id, Type::U64));
        } else {
            let ty = match name(input)?.to_string().as_str() {
                "u64" => Type::U64,
                "bool" => Type::Bool,
                _ => return Err(input.error("expected u64 or bool input")),
            };
            // The scalar translator accepts one optional leading underscore
            // on unused parameters. Normalize it for the proposed revision.
            fields.push(field(id.strip_prefix('_').unwrap_or(&id), ty));
        }
        if !input.is_empty() {
            input.parse::<Token![,]>()?;
        }
    }
    if fields.is_empty() {
        return Err(input.error("expected at least one input"));
    }
    if method {
        while fields[1..].iter().any(|p| p.name == fields[0].name) {
            fields[0].name.push('_');
        }
    }
    Ok(fields)
}

fn group(
    tokens: impl Iterator<Item = TokenTree>,
    delimiter: Delimiter,
) -> Result<TokenStream, String> {
    tokens
        .into_iter()
        .find_map(|t| match t {
            TokenTree::Group(g) if g.delimiter() == delimiter => Some(g.stream()),
            _ => None,
        })
        .ok_or_else(|| {
            "expected a standalone function or a closed wrapper with one entry method".into()
        })
}
fn is(token: &TokenTree, word: &str) -> bool {
    matches!(token,TokenTree::Ident(id) if id==word)
}

fn signature(bytes: &[u8]) -> Result<(bool, bool, Vec<Field>), String> {
    let tokens = tokens(bytes)?;
    let method = tokens.clone().into_iter().any(|t| is(&t, "struct"));
    let errors = tokens.clone().into_iter().any(|t| is(&t, "enum"));
    let body = if method {
        group(
            tokens.into_iter().skip_while(|t| !is(t, "impl")),
            Delimiter::Brace,
        )?
    } else {
        tokens
    };
    let args = group(
        body.into_iter().skip_while(|t| !is(t, "fn")),
        Delimiter::Parenthesis,
    )?;
    let parser = |stream: ParseStream| arguments(stream, method);
    let inputs = parser.parse2(args).map_err(|e| location(e.span(), e))?;
    Ok((method, errors, inputs))
}

/// Build an unapproved equality manifest from a complete, supported Rust file.
/// No solver, compiler, provider, policy lookup or filesystem write occurs.
pub fn starter(bytes: &[u8], contract: Option<&[u8]>, id: &str) -> Result<Starter, String> {
    let (method, errors, inputs) = signature(bytes)?;
    let mut roles = if method {
        vec![("ok", Type::Bool), ("bits", Type::U64)]
    } else {
        vec![("value", Type::U64)]
    };
    if errors {
        roles.push(("error", Type::U64));
    }
    let mut outputs = vec![];
    for side in ["base", "candidate"] {
        for (role, ty) in &roles {
            let mut output = format!("{side}_{role}");
            if !method {
                while inputs.iter().any(|f| f.name == output) {
                    output.push('_');
                }
            }
            outputs.push(field(&output, *ty));
        }
    }
    let requirements = roles
        .iter()
        .enumerate()
        .map(|(i, (role, _))| Requirement {
            id: format!("{id}-{role}"),
            revision: 1,
            required: true,
            approved: false,
            description: format!("Preserve the {role} output on every declared input."),
            when: Expr::Bool(true),
            assert: Expr::Eq(
                Box::new(Expr::Ref(outputs[i].name.clone())),
                Box::new(Expr::Ref(outputs[i + roles.len()].name.clone())),
            ),
        })
        .collect();
    let mut spec = Specification {
        version: 1,
        scope: "Draft for an equivalent refactor.".into(),
        inputs,
        outputs,
        definitions: vec![],
        requirements,
    };
    let (kind, symbol, domain) = if method {
        let encoded = serde_json::to_vec(&spec).map_err(|e| e.to_string())?;
        let pair = Pair::load(&encoded, bytes, bytes, contract)?;
        let a = &pair.units[0].api;
        let domain = if a.signed {
            "all signed i64 values encoded as raw u64 bits"
        } else {
            "all u64 wrapper values"
        };
        ("result", format!("{}::{}", a.wrapper, a.method), domain)
    } else {
        if contract.is_some() {
            return Err("a standalone function takes no trait file".into());
        }
        let f = translate(bytes, &spec.inputs)?;
        let model = Model {
            version: 1,
            bindings: spec
                .outputs
                .iter()
                .map(|out| Binding {
                    name: out.name.clone(),
                    value: f.value.clone(),
                })
                .collect(),
        };
        Evaluator::new(&spec, &model)?;
        (
            "function",
            f.name,
            "the full declared integer and Boolean input domain",
        )
    };
    spec.scope=format!("Draft for an equivalent refactor of {symbol} over {domain}. Confirm units, assumptions and intended changes independently. Equal outputs can share the same defect.");
    Ok(Starter { kind, symbol, spec })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infer_distinct_names_without_relabeling_colliding_inputs() {
        let source = b"pub fn project(base_value:u64, _candidate_value:u64)->u64 { base_value }";
        let draft = starter(source, None, "entry").unwrap();
        assert_eq!(draft.spec.outputs[0].name, "base_value_");
        assert_eq!(draft.spec.outputs[1].name, "candidate_value_");
        let wrapper=b"pub struct Total(i64); impl Total {pub fn keep(self,receiver:Self)->Result<Self,()>{Ok(receiver)}}";
        let draft = starter(wrapper, None, "entry").unwrap();
        assert_eq!(draft.spec.inputs[0].name, "receiver_");
        assert_eq!(draft.spec.inputs[1].name, "receiver");
        assert!(draft.spec.scope.contains("signed i64"));
    }

    #[test]
    fn a_signature_hint_never_authorizes_a_body_or_ambiguous_binding() {
        for source in [
            "pub fn f(x:u64, _x:u64)->u64 {x}",
            "pub fn f(x:u64)->u64{x} pub fn ignored(x:u64)->u64{x}",
            "pub fn f(x:u64)->u64{x+1}",
            "pub struct Units(u64); impl Units{pub fn f(self)->Result<Self,()>{Ok(self)} fn extra(self)->Result<Self,()>{Ok(self)}}",
        ]{
            assert!(starter(source.as_bytes(),None,"entry").is_err(),"{source}");
        }
    }
}
