//! Resolve only consuming inherent calls. Arguments are existing wrapper
//! values, so substitutions always refer to one original input bit pattern.
use super::{end, ident, word, wrapped, Errors, Field, Return, Scope};
use parallax_engine::ir::{Expr, Type};
use proc_macro2::TokenStream;
use serde::Serialize;
use std::{cell::RefCell, collections::BTreeMap};
use syn::{
    braced, parenthesized,
    parse::{ParseStream, Parser},
    Result, Token,
};

#[derive(Serialize)]
pub(in crate::fallible) struct Call {
    caller: String,
    method: String,
    inputs: Vec<String>,
}

struct Method {
    parameters: Vec<Field>,
    body: TokenStream,
}

#[derive(Default)]
pub(super) struct Methods {
    definitions: BTreeMap<String, Method>,
    active: RefCell<Vec<String>>,
    calls: RefCell<Vec<Call>>,
}

impl Methods {
    pub(super) fn read(
        &mut self,
        input: ParseStream,
        wrapper: &str,
        entry: &str,
        errors: Option<&Errors>,
    ) -> Result<()> {
        while !input.is_empty() {
            // Limit distinct callees and total expansion separately. Even
            // acyclic diamonds can duplicate their tails exponentially.
            if self.definitions.len() >= 8 {
                return Err(input.error("more than eight helpers"));
            }
            input.parse::<Token![fn]>()?;
            let id = ident(input)?;
            if id == entry || self.definitions.contains_key(&id) {
                return Err(input.error("duplicate method"));
            }
            let args;
            parenthesized!(args in input);
            args.parse::<Token![self]>()?;
            let mut parameters = vec![Field {
                name: "self".into(),
                ty: Type::U64,
            }];
            while !args.is_empty() {
                args.parse::<Token![,]>()?;
                if args.is_empty() {
                    break;
                }
                let name = ident(&args)?;
                if parameters.len() >= 16
                    || name == wrapper
                    || parameters.iter().any(|p| p.name == name)
                {
                    return Err(args.error("too many or conflicting helper arguments"));
                }
                args.parse::<Token![:]>()?;
                wrapped(&args, wrapper)?;
                parameters.push(Field {
                    name,
                    ty: Type::U64,
                });
            }
            input.parse::<Token![->]>()?;
            word(input, "Result")?;
            input.parse::<Token![<]>()?;
            wrapped(input, wrapper)?;
            input.parse::<Token![,]>()?;
            Errors::ty(errors, input)?;
            input.parse::<Token![>]>()?;
            let body;
            braced!(body in input);
            self.definitions.insert(
                id,
                Method {
                    parameters,
                    body: body.parse()?,
                },
            );
        }
        Ok(())
    }

    pub(super) fn finish(self, input: ParseStream) -> Result<Vec<Call>> {
        let calls = self.calls.into_inner();
        // Only visited bodies were consumed by the closed grammar. An
        // unvisited declaration could otherwise carry unchecked tokens.
        if self
            .definitions
            .keys()
            .any(|key| !calls.iter().any(|c| c.method == *key))
        {
            return Err(input.error("unreachable private method"));
        }
        Ok(calls)
    }
}

impl Scope<'_> {
    pub(super) fn call(&self, input: ParseStream, borrowed: bool, depth: u8) -> Result<Return> {
        let receiver = self.argument(input, borrowed, true)?;
        input.parse::<Token![.]>()?;
        let id = ident(input)?;
        let helpers = self.methods;
        let method = helpers
            .definitions
            .get(&id)
            .ok_or_else(|| input.error("unresolved inherent method"))?;
        if helpers.active.borrow().contains(&id) || helpers.calls.borrow().len() >= 32 {
            return Err(input.error("recursive or excessive method expansion"));
        }
        let args;
        parenthesized!(args in input);
        let Expr::Ref(receiver) = receiver else {
            return Err(input.error("expected receiver"));
        };
        let mut bindings = vec![receiver];
        for _ in &method.parameters[1..] {
            if bindings.len() > 1 {
                args.parse::<Token![,]>()?;
            }
            let Expr::Ref(arg) = self.argument(&args, borrowed, true)? else {
                return Err(args.error("expected wrapper"));
            };
            if bindings.contains(&arg) {
                return Err(args.error("repeated move of wrapper"));
            }
            bindings.push(arg);
        }
        if bindings.len() > 1 {
            args.parse::<Option<Token![,]>>()?;
        }
        end(&args)?;
        helpers.calls.borrow_mut().push(Call {
            caller: self.current.to_owned(),
            method: id.clone(),
            inputs: bindings.clone(),
        });
        helpers.active.borrow_mut().push(id.clone());
        let scope = Scope {
            fields: &method.parameters,
            bindings: &bindings,
            current: &id,
            ..*self
        };
        // Consume the full body in the caller's argument environment. The
        // outer condition budget follows the call even in an infeasible arm.
        let parser = |body: ParseStream| scope.expression(body, false, depth);
        let result = parser.parse2(method.body.clone());
        helpers.active.borrow_mut().pop();
        result
    }
}
