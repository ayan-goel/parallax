//! An allowlist grammar. Unsupported syntax never reaches rustc.

mod guards;
mod methods;

use parallax_engine::ir::{Expr, Field, Type};
use proc_macro2::{Span, TokenStream};
use syn::{
    braced, parenthesized,
    parse::{ParseStream, Parser},
    Error, Ident, LitInt, Result, Token,
};

pub(crate) struct Function {
    pub name: String,
    pub start_line: usize,
    pub end_line: usize,
    pub value: Expr,
    pub tokens: String,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Grammar {
    Branches,
    Guards,
    Chains,
    Method,
}

pub(crate) fn translate(bytes: &[u8], fields: &[Field]) -> std::result::Result<Function, String> {
    translate_with(bytes, fields, Grammar::Chains)
}

pub(crate) fn translate_with(
    bytes: &[u8],
    fields: &[Field],
    grammar: Grammar,
) -> std::result::Result<Function, String> {
    let tokens = tokens(bytes)?;
    let parser = |stream: ParseStream| function(stream, fields, grammar);
    let mut parsed = parser
        .parse2(tokens.clone())
        .map_err(|e| location(e.span(), e))?;
    // INVARIANT: parse2 consumed every token, including all delimited substreams.
    // Replay preserves the validated Rust operations independently of IR lowering.
    parsed.tokens = tokens.to_string();
    Ok(parsed)
}

// All restricted Rust diagnostics share the same lexical limits. Apply
// these before expanding any token tree or inspecting statement structure.
pub(crate) fn tokens(bytes: &[u8]) -> std::result::Result<TokenStream, String> {
    let source = std::str::from_utf8(bytes).map_err(|_| "1:1 expected UTF-8 Rust source")?;
    // Bound token-tree depth before lexing to avoid recursive parser exhaustion.
    // Branch depth is checked separately because else-if chains are flat tokens.
    if source.len() > 16384 {
        return Err("1:1 source exceeds 16 KiB".into());
    }
    let mut depth = 0usize;
    for (line, text) in source.lines().enumerate() {
        let code = text.split("//").next().unwrap();
        if !code.is_ascii() || code.contains("/*") || code.contains(['\'', '"', '#', '\\']) {
            return Err(format!("{}:1 unsupported lexical syntax", line + 1));
        }
        for ch in code.chars() {
            match ch {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = depth.saturating_sub(1),
                _ => {}
            }
            if depth > 16 {
                return Err(format!("{}:1 excessive nesting", line + 1));
            }
        }
    }
    source
        .parse::<TokenStream>()
        .map_err(|e| location(e.span(), e))
}

pub(crate) fn location(span: Span, error: impl std::fmt::Display) -> String {
    let start = span.start();
    format!("{}:{} {error}", start.line, start.column + 1)
}

fn end(stream: ParseStream) -> Result<()> {
    if stream.is_empty() {
        Ok(())
    } else {
        Err(stream.error("unexpected syntax"))
    }
}

pub(crate) fn name(stream: ParseStream) -> Result<Ident> {
    let id: Ident = stream.parse()?;
    if !id
        .to_string()
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(Error::new(id.span(), "expected plain ASCII identifier"));
    }
    Ok(id)
}

fn expect(stream: ParseStream, spelling: &str) -> Result<()> {
    let id = name(stream)?;
    if id != spelling {
        return Err(Error::new(id.span(), format!("expected {spelling}")));
    }
    Ok(())
}

fn number(stream: ParseStream) -> Result<u64> {
    let lit: LitInt = stream.parse()?;
    if !lit
        .to_string()
        .bytes()
        .all(|b| b.is_ascii_digit() || b == b'_')
    {
        return Err(Error::new(
            lit.span(),
            "expected unsuffixed decimal integer",
        ));
    }
    lit.base10_parse()
}

struct Inputs<'a> {
    parameters: Vec<(String, &'a Field)>,
    grammar: Grammar,
}

impl<'a> Inputs<'a> {
    fn parse(args: ParseStream, fields: &'a [Field], grammar: Grammar) -> Result<Self> {
        let mut inputs = Self {
            parameters: vec![],
            grammar,
        };
        for f in fields {
            if args.peek(Token![self]) || args.peek(Token![&]) {
                return Err(args.error("method receivers and reference parameters are unsupported"));
            }
            let id = name(args)?;
            let spelling = id.to_string();
            if (spelling != f.name && spelling != format!("_{}", f.name))
                || inputs.find(&id).is_some()
            {
                return Err(Error::new(
                    id.span(),
                    format!("expected unique parameter '{}'", f.name),
                ));
            }
            args.parse::<Token![:]>()?;
            let ty = match f.ty {
                Type::U64 => "u64",
                Type::Bool => "bool",
                Type::U128 => return Err(args.error("only bool and u64 inputs are supported")),
            };
            expect(args, ty).map_err(|error| {
                Error::new(
                    error.span(),
                    format!(
                        "expected {ty} for parameter '{}' (only bool or u64 supported)",
                        f.name
                    ),
                )
            })?;
            inputs.parameters.push((spelling, f));
            if !args.is_empty() {
                args.parse::<Token![,]>()?;
            }
        }
        end(args)?;
        Ok(inputs)
    }

    fn find(&self, id: &Ident) -> Option<&Field> {
        self.parameters
            .iter()
            .find(|(n, _)| id == n.as_str())
            .map(|(_, f)| *f)
    }

    fn arg(&self, stream: ParseStream, ty: Type) -> Result<Expr> {
        let id = name(stream)?;
        self.find(&id)
            .filter(|f| f.ty == ty)
            .map(|f| Expr::Ref(f.name.clone()))
            .ok_or_else(|| Error::new(id.span(), format!("expected a {ty:?} parameter")))
    }

    fn choice(&self, stream: ParseStream) -> Result<Choice> {
        stream.parse::<Token![if]>()?;
        let test = self.test(stream)?;
        let yes = constant_block(stream)?;
        stream.parse::<Token![else]>()?;
        let no = constant_block(stream)?;
        Ok(Choice { test, yes, no })
    }

    fn block(&self, stream: ParseStream, depth: usize) -> Result<Expr> {
        let block;
        braced!(block in stream);
        let value = self.tail(&block, depth)?;
        end(&block)?;
        Ok(value)
    }

    // Typecheck both branches even when the guard is statically predictable.
    // The resulting expression evaluates only the chosen branch.
    fn tail(&self, stream: ParseStream, depth: usize) -> Result<Expr> {
        if stream.peek(Token![if]) {
            if depth >= 8 {
                return Err(stream.error("more than eight nested return conditions"));
            }
            stream.parse::<Token![if]>()?;
            let test = self.test(stream)?;
            let yes = self.block(stream, depth + 1)?;
            stream.parse::<Token![else]>()?;
            let no = if stream.peek(Token![if]) {
                self.tail(stream, depth + 1)?
            } else {
                self.block(stream, depth + 1)?
            };
            return Ok(Expr::If(Box::new(test), Box::new(yes), Box::new(no)));
        }
        if stream.peek(LitInt) {
            return Ok(Expr::U64(number(stream)?));
        }
        if stream.peek(Ident) {
            return self.arg(stream, Type::U64);
        }
        self.scale(stream, None)
    }

    fn body(&self, stream: ParseStream) -> Result<Expr> {
        if !stream.peek(Token![let]) {
            return self.tail(stream, 0);
        }
        // The only local is a total conditional literal, eagerly computed and
        // consumed once. Reject shadowing and any unused, possibly failing code.
        stream.parse::<Token![let]>()?;
        let id = name(stream)?;
        if self.find(&id).is_some() {
            return Err(Error::new(id.span(), "parameter shadowing"));
        }
        stream.parse::<Token![=]>()?;
        let choice = self.choice(stream)?;
        stream.parse::<Token![;]>()?;
        self.scale(stream, Some((id, choice)))
    }

    fn scale(&self, stream: ParseStream, factor: Option<(Ident, Choice)>) -> Result<Expr> {
        let fraction;
        parenthesized!(fraction in stream);
        let product;
        parenthesized!(product in fraction);
        expect(&product, "u128")?;
        product.parse::<Token![::]>()?;
        expect(&product, "from")?;
        let arg;
        parenthesized!(arg in product);
        let Expr::Ref(input) = self.arg(&arg, Type::U64)? else {
            unreachable!()
        };
        end(&arg)?;
        product.parse::<Token![*]>()?;
        let fixed = if let Some((id, _)) = &factor {
            expect(&product, &id.to_string())?;
            0
        } else {
            number(&product)?
        };
        end(&product)?;
        fraction.parse::<Token![/]>()?;
        let divisor = number(&fraction)?;
        end(&fraction)?;
        let cast = stream.parse::<Token![as]>()?;
        expect(stream, "u64")?;

        // Two u64 operands always fit in a u128 product. Bounding each factor
        // by a positive divisor proves that the final Rust cast loses no bits.
        let max = factor.as_ref().map_or(fixed, |(_, c)| c.yes.max(c.no));
        if divisor == 0 || max > divisor {
            return Err(Error::new(
                cast.span,
                "cannot prove nonzero divisor and lossless u64 cast",
            ));
        }
        let scale = |k| {
            let value = Expr::Wide(Box::new(Expr::Ref(input.clone())));
            let product = Expr::Mul(Box::new(value), k);
            Expr::Narrow(Box::new(Expr::Div(Box::new(product), divisor)))
        };
        Ok(match factor {
            Some((_, c)) => c.map(scale),
            None => scale(fixed),
        })
    }
}

fn constant_block(stream: ParseStream) -> Result<u64> {
    let block;
    braced!(block in stream);
    let value = number(&block)?;
    end(&block)?;
    Ok(value)
}

struct Choice {
    test: Expr,
    yes: u64,
    no: u64,
}
impl Choice {
    fn map(self, f: impl Fn(u64) -> Expr) -> Expr {
        Expr::If(
            Box::new(self.test),
            Box::new(f(self.yes)),
            Box::new(f(self.no)),
        )
    }
}

fn function(stream: ParseStream, fields: &[Field], grammar: Grammar) -> Result<Function> {
    // Reject the entire item rather than stripping a receiver or extracting
    // a nested body whose meaning depends on the surrounding type.
    if stream.peek(Token![impl]) {
        return Err(stream.error("impl blocks are unsupported. Expected one standalone pub fn"));
    }
    if stream.peek(Token![trait]) || (stream.peek(Token![pub]) && stream.peek2(Token![trait])) {
        return Err(stream.error("traits are unsupported. Expected one standalone pub fn"));
    }
    if stream.peek(Token![fn]) {
        return Err(stream.error(
            "expected one standalone pub fn. Private functions and methods are unsupported",
        ));
    }
    let start_line = stream.parse::<Token![pub]>()?.span.start().line;
    stream.parse::<Token![fn]>()?;
    let id = name(stream)?;
    let args;
    parenthesized!(args in stream);
    let inputs = Inputs::parse(&args, fields, grammar)?;
    stream.parse::<Token![->]>()?;
    expect(stream, "u64").map_err(|error| {
        Error::new(
            error.span(),
            "expected u64 return type. Wrappers and Result are unsupported",
        )
    })?;
    let body;
    let end_line = braced!(body in stream).span.close().end().line;
    // Method bodies are a separate whole-function grammar. The paired
    // source frontend and all historical reports keep their rejection rules.
    let value = if grammar == Grammar::Method {
        inputs.method(&body)?
    } else {
        inputs.body(&body)?
    };
    end(&body)?;
    if !stream.is_empty() {
        return Err(
            stream.error("expected one standalone function. Additional items are unsupported")
        );
    }
    Ok(Function {
        name: id.to_string(),
        start_line,
        end_line,
        value,
        tokens: String::new(),
    })
}

#[cfg(test)]
mod tests;
