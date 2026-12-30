//! Recognize the wrapper and its complete public interface before lowering bodies.
use super::{end, ident, word, wrapped, Errors, Field, Interface, Methods, Scope, Unit};
use crate::parse::{location, name, tokens};
use syn::{
    braced, parenthesized,
    parse::{ParseStream, Parser},
    Result, Token,
};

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
        Errors::ty(self.errors, input)?;
        input.parse::<Token![>]>()?;
        Ok((method, borrowed))
    }
}

pub(in crate::fallible) fn parse(
    bytes: &[u8],
    fields: &[Field],
) -> std::result::Result<Unit, String> {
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
        let errors = Errors::read(input, &wrapper)?;
        let mut methods = Methods::default();
        let bindings: Vec<_> = fields.iter().map(|f| f.name.clone()).collect();
        let scope = Scope {
            methods: &methods,
            errors: errors.as_ref(),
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
            methods.read(&body, &wrapper, &method, errors.as_ref())?;
        }
        end(&body)?;
        let scope = Scope {
            wrapper: &wrapper,
            fields,
            signed,
            methods: &methods,
            errors: errors.as_ref(),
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
                errors,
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
