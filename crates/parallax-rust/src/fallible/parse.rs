//! Consume a whole, closed Rust unit. No imports, derives, coercions,
//! user-defined operators or additional items can change name resolution.
mod methods;
use super::arithmetic::{ordered, Return};
use crate::parse::{location, name, tokens};
pub(super) use methods::Call;
use methods::Methods;
use parallax_engine::ir::{
    Expr::{self, *},
    Field,
};
use serde::Serialize;
use syn::{
    braced, parenthesized,
    parse::{ParseStream, Parser},
    Error, LitInt, Result, Token,
};

#[derive(Debug, Serialize, PartialEq)]
pub(super) struct Interface {
    pub wrapper: String,
    pub public_field: bool,
    pub signed: bool,
    pub interface: Option<String>,
    pub method: String,
    pub borrowed: bool,
}

pub(super) struct Unit {
    pub api: Interface,
    pub tokens: String,
    pub result: Return,
    pub calls: Vec<Call>,
}

fn end(input: ParseStream) -> Result<()> {
    if input.is_empty() {
        Ok(())
    } else {
        Err(input.error("unexpected tokens"))
    }
}
fn ident(input: ParseStream) -> Result<String> {
    let id = name(input)?;
    if matches!(
        id.to_string().as_str(),
        "Result"
            | "Ok"
            | "Err"
            | "u64"
            | "i64"
            | "bool"
            | "__parallax_call"
            | "__parallax_args"
            | "__parallax_value"
    ) {
        return Err(Error::new(id.span(), "reserved name"));
    }
    Ok(id.to_string())
}
fn word(input: ParseStream, text: &str) -> Result<()> {
    let id = name(input)?;
    if id != text {
        return Err(Error::new(id.span(), format!("expected {text}")));
    }
    Ok(())
}
fn unit(input: ParseStream) -> Result<()> {
    let empty;
    parenthesized!(empty in input);
    end(&empty)
}
fn wrapped(input: ParseStream, wrapper: &str) -> Result<()> {
    if input.peek(Token![Self]) {
        input.parse::<Token![Self]>()?;
        Ok(())
    } else {
        word(input, wrapper)
    }
}

struct Scope<'a> {
    wrapper: &'a str,
    fields: &'a [Field],
    methods: &'a Methods,
    bindings: &'a [String],
    current: &'a str,
    signed: bool,
}

impl Scope<'_> {
    fn signature(&self, input: ParseStream, declaration: bool) -> Result<(String, bool)> {
        input.parse::<Token![fn]>()?;
        let method = ident(input)?;
        let args;
        parenthesized!(args in input);
        let borrowed = args.parse::<Option<Token![&]>>()?.is_some();
        args.parse::<Token![self]>()?;
        for field in &self.fields[1..] {
            args.parse::<Token![,]>()?;
            let id = ident(&args)?;
            if id != field.name || id == self.wrapper {
                return Err(args.error("expected named wrapper parameter in manifest order"));
            }
            args.parse::<Token![:]>()?;
            wrapped(&args, self.wrapper)?;
        }
        args.parse::<Option<Token![,]>>()?;
        end(&args)?;
        input.parse::<Token![->]>()?;
        word(input, "Result")?;
        input.parse::<Token![<]>()?;
        // Returning Result<Self, ()> requires a Sized bound on an open trait.
        // This subset admits only concrete return types on declarations.
        if declaration {
            word(input, self.wrapper)?;
        } else {
            wrapped(input, self.wrapper)?;
        }
        input.parse::<Token![,]>()?;
        unit(input)?;
        input.parse::<Token![>]>()?;
        Ok((method, borrowed))
    }

    fn argument(&self, input: ParseStream, borrowed: bool, whole: bool) -> Result<Expr> {
        if input.peek(Token![self]) {
            if borrowed && whole {
                return Err(input.error("cannot move borrowed wrapper"));
            }
            input.parse::<Token![self]>()?;
            return Ok(Ref(self.bindings[0].clone()));
        }
        let id = ident(input)?;
        let pos = self.fields[1..]
            .iter()
            .position(|f| f.name == id)
            .ok_or_else(|| input.error("unknown wrapper parameter"))?;
        Ok(Ref(self.bindings[pos + 1].clone()))
    }

    fn field(&self, input: ParseStream) -> Result<Expr> {
        let value = self.argument(input, false, false)?;
        input.parse::<Token![.]>()?;
        if input.parse::<LitInt>()?.to_string() != "0" {
            return Err(input.error("expected field .0"));
        }
        Ok(value)
    }

    fn operand(&self, input: ParseStream) -> Result<Expr> {
        if !input.peek(LitInt) && !input.peek(Token![-]) {
            return self.field(input);
        }
        let neg = input.parse::<Option<Token![-]>>()?.is_some();
        let n: LitInt = input.parse()?;
        if !n
            .to_string()
            .bytes()
            .all(|c| c.is_ascii_digit() || c == b'_')
        {
            return Err(input.error("expected unsuffixed decimal"));
        }
        let value = n.base10_parse::<u64>()?;
        if (!self.signed && neg) || (self.signed && value > i64::MAX as u64 + u64::from(neg)) {
            return Err(input.error("literal outside the wrapper domain"));
        }
        Ok(U64(if neg { value.wrapping_neg() } else { value }))
    }

    fn condition(&self, input: ParseStream) -> Result<Expr> {
        let left = Box::new(ordered(self.field(input)?, self.signed));
        let right = || {
            self.operand(input)
                .map(|v| Box::new(ordered(v, self.signed)))
        };
        macro_rules! op {
            ($token:tt,$emit:expr) => {
                if input.peek(Token![$token]) {
                    input.parse::<Token![$token]>()?;
                    return Ok($emit);
                }
            };
        }
        op!(==,Eq(left,right()?));
        op!(!=,Not(Eq(left,right()?).into()));
        op!(<=,Le(left,right()?));
        op!(>=,Le(right()?,left));
        op!(<,Lt(left,right()?));
        op!(>,Lt(right()?,left));
        Err(input.error("expected an integer comparison"))
    }

    fn arithmetic(&self, input: ParseStream, left: Expr, map: bool) -> Result<Return> {
        input.parse::<Token![.]>()?;
        let subtract = match name(input)?.to_string().as_str() {
            "checked_sub" => true,
            "checked_add" => false,
            _ => return Err(input.error("expected checked_add or checked_sub")),
        };
        let rhs;
        parenthesized!(rhs in input);
        let right = self.operand(&rhs)?;
        end(&rhs)?;
        if map {
            input.parse::<Token![.]>()?;
            word(input, "map")?;
            let ctor;
            parenthesized!(ctor in input);
            wrapped(&ctor, self.wrapper)?;
            end(&ctor)?;
        }
        input.parse::<Token![.]>()?;
        word(input, "ok_or")?;
        let err;
        parenthesized!(err in input);
        unit(&err)?;
        end(&err)?;
        if !map {
            input.parse::<Token![?]>()?;
        }
        Ok(Return::checked(left, right, self.signed, subtract))
    }

    fn block(&self, input: ParseStream, borrowed: bool, depth: u8) -> Result<Return> {
        let body;
        braced!(body in input);
        let result = self.expression(&body, borrowed, depth)?;
        end(&body)?;
        Ok(result)
    }

    fn expression(&self, input: ParseStream, borrowed: bool, depth: u8) -> Result<Return> {
        if input.peek(Token![if]) {
            // Else-if chains add no delimiter depth. Bound them separately.
            if depth >= 8 {
                return Err(input.error("at most eight conditions on a path"));
            }
            input.parse::<Token![if]>()?;
            let test = self.condition(input)?;
            let yes = self.block(input, borrowed, depth + 1)?;
            input.parse::<Token![else]>()?;
            let no = if input.peek(Token![if]) {
                self.expression(input, borrowed, depth + 1)?
            } else {
                self.block(input, borrowed, depth + 1)?
            };
            return Ok(Return::branch(test, yes, no));
        }
        let head = input.fork().parse::<syn::Ident>().ok();
        if head.as_ref().is_some_and(|s| s == "Err") {
            word(input, "Err")?;
            let arg;
            parenthesized!(arg in input);
            unit(&arg)?;
            end(&arg)?;
            return Ok(Return {
                ok: Bool(false),
                bits: U64(0),
            });
        }
        if head.as_ref().is_some_and(|s| s == "Ok") {
            word(input, "Ok")?;
            let arg;
            parenthesized!(arg in input);
            let bits = if arg.peek(Token![Self])
                || arg
                    .fork()
                    .parse::<syn::Ident>()
                    .is_ok_and(|id| id == self.wrapper)
            {
                wrapped(&arg, self.wrapper)?;
                let inner;
                parenthesized!(inner in arg);
                end(&arg)?;
                let field = self.operand(&inner)?;
                if !inner.is_empty() {
                    if !matches!(field, Ref(_)) {
                        return Err(inner.error("expected integer receiver field"));
                    }
                    let value = self.arithmetic(&inner, field, false)?;
                    end(&inner)?;
                    return Ok(value);
                }
                field
            } else {
                self.argument(&arg, borrowed, true)?
            };
            end(&arg)?;
            return Ok(Return {
                ok: Bool(true),
                bits,
            });
        }
        if input.peek3(syn::Ident) {
            return self.call(input, borrowed, depth);
        }
        let left = self.field(input)?;
        self.arithmetic(input, left, true)
    }
}

pub(super) fn parse(bytes: &[u8], fields: &[Field]) -> std::result::Result<Unit, String> {
    let tokens = tokens(bytes)?;
    let parser = |input: ParseStream| {
        input.parse::<Token![pub]>()?;
        input.parse::<Token![struct]>()?;
        let wrapper = ident(input)?;
        let field;
        parenthesized!(field in input);
        let public_field = field.parse::<Option<Token![pub]>>()?.is_some();
        let signed = match name(&field)?.to_string().as_str() {
            "u64" => false,
            "i64" => true,
            _ => return Err(field.error("expected u64 or i64")),
        };
        end(&field)?;
        input.parse::<Token![;]>()?;
        let mut methods = Methods::default();
        let bindings: Vec<_> = fields.iter().map(|f| f.name.clone()).collect();
        let scope = Scope {
            methods: &methods,
            bindings: &bindings,
            current: "",
            wrapper: &wrapper,
            fields,
            signed,
        };
        let mut interface = None;
        let mut declared = None;
        if input.peek(Token![pub]) {
            input.parse::<Token![pub]>()?;
            input.parse::<Token![trait]>()?;
            let name = ident(input)?;
            if name == wrapper {
                return Err(input.error("trait name duplicates wrapper"));
            }
            let decl;
            braced!(decl in input);
            declared = Some(scope.signature(&decl, true)?);
            decl.parse::<Token![;]>()?;
            end(&decl)?;
            interface = Some(name);
        }
        input.parse::<Token![impl]>()?;
        if let Some(name) = &interface {
            word(input, name)?;
            input.parse::<Token![for]>()?;
        }
        word(input, &wrapper)?;
        let body;
        braced!(body in input);
        if interface.is_none() {
            body.parse::<Token![pub]>()?;
        }
        let (method, borrowed) = scope.signature(&body, false)?;
        if declared.is_some_and(|(m, b)| m != method || b != borrowed) {
            return Err(body.error("trait and implementation disagree"));
        }
        let entry;
        braced!(entry in body);
        if interface.is_none() {
            methods.read(&body, &wrapper, &method)?;
        }
        end(&body)?;
        let scope = Scope {
            wrapper: &wrapper,
            fields,
            signed,
            methods: &methods,
            bindings: &bindings,
            current: &method,
        };
        let result = scope.expression(&entry, borrowed, 0)?;
        end(&entry)?;
        let calls = methods.finish(input)?;
        Ok((
            Interface {
                wrapper,
                public_field,
                signed,
                interface,
                method,
                borrowed,
            },
            result,
            calls,
        ))
    };
    let (api, result, calls) = parser
        .parse2(tokens.clone())
        .map_err(|e| location(e.span(), e))?;
    Ok(Unit {
        api,
        result,
        tokens: tokens.to_string(),
        calls,
    })
}
