//! A separately compiled contract may declare a signature but no behavior.
use super::{end, ident, word, Field};
use crate::parse::{location, tokens};
use syn::{
    braced, parenthesized,
    parse::{ParseStream, Parser},
    Result, Token,
};

pub(crate) struct Contract {
    pub(in crate::fallible) name: String,
    pub(in crate::fallible) signature: (String, bool),
    pub(crate) sha256: String,
    // Only this parser can construct the token stream passed to rustc.
    checked_tokens: String,
}

pub(super) fn associated(input: ParseStream) -> Result<()> {
    input.parse::<Token![Self]>()?;
    input.parse::<Token![::]>()?;
    word(input, "Error")
}

impl Contract {
    pub(crate) fn source(&self) -> &str {
        &self.checked_tokens
    }
    pub(in crate::fallible) fn read(
        bytes: &[u8],
        fields: &[Field],
    ) -> std::result::Result<Self, String> {
        let source = tokens(bytes)?;
        let parse = |input: ParseStream| {
            input.parse::<Token![pub]>()?;
            input.parse::<Token![trait]>()?;
            let name = ident(input)?;
            input.parse::<Token![:]>()?;
            word(input, "Sized")?;
            let body;
            braced!(body in input);
            body.parse::<Token![type]>()?;
            word(&body, "Error")?;
            body.parse::<Token![;]>()?;
            body.parse::<Token![fn]>()?;
            let method = ident(&body)?;
            let args;
            parenthesized!(args in body);
            let borrowed = args.parse::<Option<Token![&]>>()?.is_some();
            args.parse::<Token![self]>()?;
            for field in &fields[1..] {
                args.parse::<Token![,]>()?;
                word(&args, &field.name)?;
                args.parse::<Token![:]>()?;
                args.parse::<Token![Self]>()?;
            }
            args.parse::<Option<Token![,]>>()?;
            end(&args)?;
            body.parse::<Token![->]>()?;
            word(&body, "Result")?;
            body.parse::<Token![<]>()?;
            body.parse::<Token![Self]>()?;
            body.parse::<Token![,]>()?;
            associated(&body)?;
            body.parse::<Token![>]>()?;
            body.parse::<Token![;]>()?;
            end(&body)?;
            Ok((name, (method, borrowed)))
        };
        let (name, signature) = parse
            .parse2(source.clone())
            .map_err(|e| location(e.span(), e))?;
        Ok(Self {
            name,
            signature,
            sha256: crate::digest(bytes),
            checked_tokens: source.to_string(),
        })
    }
}
