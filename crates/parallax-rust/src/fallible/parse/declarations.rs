//! Recognize the wrapper and its complete public interface before lowering bodies.
use super::{
    end,
    external::{associated, Contract},
    ident, word, wrapped, Errors, Field, Interface, Methods, Scope, Unit,
};
use crate::parse::{location, name, tokens};
use syn::{
    braced, parenthesized,
    parse::{ParseStream, Parser},
    Result, Token,
};

impl Scope<'_> {
    fn signature(
        &self,
        input: ParseStream,
        declaration: bool,
        external: bool,
    ) -> Result<(String, bool)> {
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
        if external {
            associated(input)?;
        } else {
            Errors::ty(self.errors, input)?;
        }
        input.parse::<Token![>]>()?;
        Ok((method, borrowed))
    }
}

pub(in crate::fallible) fn parse(
    bytes: &[u8],
    fields: &[Field],
    contract: Option<&Contract>,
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
        if let Some(contract) = contract {
            if wrapper == "contract" {
                return Err(input.error("wrapper shadows trait crate"));
            }
            interface = Some(format!("contract::{}", contract.name));
            declared = Some(contract.signature.clone());
        } else if input.peek(Token![pub]) {
            input.parse::<Token![pub]>()?;
            input.parse::<Token![trait]>()?;
            let name = ident(input)?;
            if name == wrapper {
                return Err(input.error("trait name duplicates wrapper"));
            }
            let decl;
            braced!(decl in input);
            declared = Some(scope.signature(&decl, true, false)?);
            decl.parse::<Token![;]>()?;
            end(&decl)?;
            interface = Some(name);
        }
        input.parse::<Token![impl]>()?;
        if let Some(name) = &interface {
            if let Some(contract) = contract {
                word(input, "contract")?;
                input.parse::<Token![::]>()?;
                word(input, &contract.name)?;
            } else {
                word(input, name)?;
            }
            input.parse::<Token![for]>()?;
        }
        word(input, &wrapper)?;
        let body;
        braced!(body in input);
        if interface.is_none() {
            body.parse::<Token![pub]>()?;
        }
        if contract.is_some() {
            body.parse::<Token![type]>()?;
            word(&body, "Error")?;
            body.parse::<Token![=]>()?;
            Errors::ty(errors.as_ref(), &body)?;
            body.parse::<Token![;]>()?;
        }
        let (method, borrowed) = scope.signature(&body, false, contract.is_some())?;
        if declared.is_some_and(|(m, b)| m != method || b != borrowed) {
            return Err(body.error("trait and implementation disagree"));
        }
        let entry;
        braced!(entry in body);
        if interface.is_none() {
            methods.read(&body, &wrapper, &method, errors.as_ref())?;
        }
        end(&body)?;
        // Rust requires inherent helpers to live outside the trait impl.
        // Select the same wrapper and reject any additional public surface.
        if contract.is_some() && !input.is_empty() {
            input.parse::<Token![impl]>()?;
            word(input, &wrapper)?;
            let private;
            braced!(private in input);
            if private.is_empty() {
                return Err(private.error("empty helper implementation"));
            }
            methods.read(&private, &wrapper, &method, errors.as_ref())?;
        }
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
