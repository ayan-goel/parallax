//! A closed module profile, not general Rust name resolution.
use quote::ToTokens;
use serde::Serialize;
use syn::{spanned::Spanned, File, ImplItem, ImplItemFn, Item, ItemImpl};

#[derive(Serialize)]
pub struct Site {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<&'static str>,
    pub name: String,
    pub line: usize,
    pub end_line: usize,
}

pub(super) fn tokens(node: &impl ToTokens) -> String {
    node.to_token_stream().to_string()
}

pub(super) fn require(ok: bool, reason: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(reason.to_string())
    }
}

fn unique<T>(mut items: impl Iterator<Item = T>, name: &str) -> Result<T, String> {
    let item = items.next().ok_or_else(|| format!("missing {name}"))?;
    if items.next().is_some() {
        return Err(format!("ambiguous {name}"));
    }
    Ok(item)
}

pub(super) struct Module {
    pub file: File,
    pub sites: Vec<Site>,
}

impl Module {
    // Only digest-matched profile bytes reach syn. Unrelated items are parsed,
    // never executed, expanded as macros, or assumed to have a translation.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "expected UTF-8 module")?;
        let file = syn::parse_file(text).map_err(|e| e.to_string())?;
        Ok(Self {
            file,
            sites: Vec::new(),
        })
    }

    pub fn wrapper(&self, name: &str, inner: &str) -> Result<(), String> {
        let item = unique(
            self.file.items.iter().filter_map(|item| match item {
                Item::Struct(s) if s.ident == name => Some(s),
                _ => None,
            }),
            name,
        )?;
        let syn::Fields::Unnamed(fields) = &item.fields else {
            return Err(format!("expected tuple {name}"));
        };
        require(
            fields.unnamed.len() == 1
                && tokens(&fields.unnamed[0].ty) == inner
                && item.generics.params.is_empty(),
            "wrong tuple field or parameters",
        )
    }

    fn implementation<'a>(
        file: &'a File,
        ty: &str,
        interface: Option<&str>,
    ) -> Result<&'a ItemImpl, String> {
        unique(
            file.items.iter().filter_map(|item| match item {
                Item::Impl(i)
                    if tokens(&i.self_ty) == ty
                        && i.trait_
                            .as_ref()
                            .map(|(_, path, _)| tokens(path))
                            .as_deref()
                            == interface =>
                {
                    Some(i)
                }
                _ => None,
            }),
            ty,
        )
    }

    pub fn associated_output(&self, ty: &str, expected: &str) -> Result<(), String> {
        let implementation = Self::implementation(&self.file, ty, Some("AmountConvertor"))?;
        let value = unique(
            implementation.items.iter().filter_map(|item| match item {
                ImplItem::Type(t) if t.ident == "Output" => Some(tokens(&t.ty)),
                _ => None,
            }),
            "associated Output",
        )?;
        require(value == expected, "unexpected associated output type")
    }

    pub fn method(
        &mut self,
        ty: &str,
        interface: Option<&str>,
        name: &str,
    ) -> Result<&ImplItemFn, String> {
        let implementation = Self::implementation(&self.file, ty, interface)?;
        let method = unique(
            implementation.items.iter().filter_map(|item| match item {
                ImplItem::Fn(f) if f.sig.ident == name => Some(f),
                _ => None,
            }),
            name,
        )?;
        let site = Site {
            file: (ty == "Currency").then_some("crates/common_enums/src/enums.rs"),
            name: format!("{ty}::{name}"),
            line: method.sig.span().start().line,
            end_line: method.block.brace_token.span.close().end().line,
        };
        self.sites.push(site);
        Ok(method)
    }
}
