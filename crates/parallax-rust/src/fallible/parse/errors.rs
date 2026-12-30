//! Fieldless local errors expose explicit, stable discriminants. Ordinal
//! position is never used as a substitute for an approved error code.
use super::{ident, unit, word};
use serde::Serialize;
use std::collections::BTreeMap;
use syn::{braced, parse::ParseStream, LitInt, Result, Token};

#[derive(Debug, Serialize, PartialEq)]
pub(in crate::fallible) struct Errors {
    name: String,
    codes: BTreeMap<String, u8>,
}

impl Errors {
    pub(super) fn read(input: ParseStream, wrapper: &str) -> Result<Option<Self>> {
        if !input.peek(Token![pub]) || !input.peek2(Token![enum]) {
            return Ok(None);
        }
        input.parse::<Token![pub]>()?;
        input.parse::<Token![enum]>()?;
        let name = ident(input)?;
        if name == wrapper {
            return Err(input.error("error type shadows wrapper"));
        }
        let body;
        braced!(body in input);
        let mut codes = BTreeMap::new();
        while !body.is_empty() {
            let variant = ident(&body)?;
            body.parse::<Token![=]>()?;
            let literal: LitInt = body.parse()?;
            let code = literal.base10_parse::<u8>()?;
            // Zero denotes success in both models and compiled observations.
            // Require explicit portable positive byte codes with no aliases.
            if code == 0
                || !literal.to_string().bytes().all(|b| b.is_ascii_digit())
                || codes.values().any(|v| *v == code)
                || codes.insert(variant, code).is_some()
            {
                return Err(body.error("expected unique variants with decimal codes 1–255"));
            }
            if !body.is_empty() {
                body.parse::<Token![,]>()?;
            }
        }
        if codes.is_empty() {
            return Err(body.error("empty error enum"));
        }
        Ok(Some(Self { name, codes }))
    }

    pub(super) fn ty(errors: Option<&Self>, input: ParseStream) -> Result<()> {
        match errors {
            None => unit(input),
            Some(e) => word(input, &e.name),
        }
    }

    pub(super) fn variant(errors: Option<&Self>, input: ParseStream) -> Result<u64> {
        Self::ty(errors, input)?;
        let Some(errors) = errors else { return Ok(0) };
        input.parse::<Token![::]>()?;
        let variant = ident(input)?;
        errors
            .codes
            .get(&variant)
            .map(|v| u64::from(*v))
            .ok_or_else(|| input.error("unknown error variant"))
    }
}
