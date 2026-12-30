//! Consume a whole, closed Rust unit. No imports, derives, coercions,
//! user-defined operators or additional items can change name resolution.
mod declarations;
pub(super) use declarations::parse;
mod errors;
mod external;
pub(crate) use external::Contract;
mod methods;
use super::arithmetic::{ordered, Return};
use crate::parse::name;
use errors::Errors;
pub(super) use methods::Call;
use methods::Methods;
use parallax_engine::ir::{
    Expr::{self, *},
    Field,
};
use serde::Serialize;
use syn::{braced, parenthesized, parse::ParseStream, Error, LitInt, Result, Token};

#[derive(Debug, Serialize, PartialEq)]
pub(super) struct Interface {
    pub wrapper: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub errors: Option<Errors>,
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
            | "__parallax_error"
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
    errors: Option<&'a Errors>,
    bindings: &'a [String],
    current: &'a str,
    signed: bool,
}

impl Scope<'_> {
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
        let code = Errors::variant(self.errors, &err)?;
        end(&err)?;
        if !map {
            input.parse::<Token![?]>()?;
        }
        Ok(Return::checked(left, right, self.signed, subtract, code))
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
            let code = Errors::variant(self.errors, &arg)?;
            end(&arg)?;
            return Ok(Return {
                ok: Bool(false),
                error: U64(code),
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
                error: U64(0),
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
