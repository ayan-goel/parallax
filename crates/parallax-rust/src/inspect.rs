//! Offline observations about one function in the restricted Rust grammar.

mod point;
pub use point::{inspect_at, Path as InspectionPath, PointInspection};
mod spans;
pub use spans::{inspect_with_spans, Expression, Guard, Position, SourceSpan, SpannedInspection};

use std::collections::BTreeSet;

use parallax_engine::ir::{Expr, Field, Specification, Type};
use proc_macro2::{LineColumn, Spacing, TokenStream, TokenTree};
use serde::Serialize;

use crate::{digest, parse};

#[derive(Debug, Serialize)]
pub struct Inspection {
    pub version: u32,
    pub target: &'static str,
    pub release_authority: bool,
    pub spec_sha256: String,
    pub source_sha256: String,
    pub function: String,
    pub start_line: usize,
    pub end_line: usize,
    pub inputs: Vec<Field>,
    pub output_type: Type,
    pub return_expression: Expr,
    /// Syntactic reads across all branches, including possibly unreachable ones.
    pub dependencies: Vec<String>,
    pub thresholds: Vec<Threshold>,
    pub scales: Vec<Scale>,
    pub mutations: Vec<String>,
    pub assumptions: Vec<&'static str>,
}

/// Source comparison and adjacent in-domain test values. The operator starts
/// at the given one-based line and column.
#[derive(Debug, Serialize)]
pub struct Threshold {
    pub input: String,
    pub operator: &'static str,
    pub value: u64,
    pub boundaries: Vec<u64>,
    pub line: usize,
    pub column: usize,
}

/// The scale's arithmetic endpoints ignore branch conditions. A conditional
/// factor has two alternatives at the same multiplication operator.
#[derive(Debug, Serialize)]
pub struct Scale {
    pub input: String,
    pub factor: u64,
    pub divisor: u64,
    pub first_positive: Option<u64>,
    pub maximum: u64,
    pub line: usize,
    pub column: usize,
}

/// Inspect one source using the manifest's input declaration. No requirement
/// is checked, no source is compiled and no AI or solver service is called.
pub fn inspect(spec: &[u8], source: &[u8]) -> Result<Inspection, String> {
    if spec.len() > 1024 * 1024 {
        return Err("specification exceeds 1 MiB".into());
    }
    let manifest: Specification =
        serde_json::from_slice(spec).map_err(|e| format!("invalid specification: {e}"))?;
    if manifest.version != 1 || !(1..=16).contains(&manifest.inputs.len()) {
        return Err("expected a version 1 specification with 1–16 inputs".into());
    }
    let mut names = BTreeSet::new();
    for field in &manifest.inputs {
        if field.name.is_empty() || field.name.len() > 128 || !names.insert(&field.name) {
            return Err(format!("invalid or duplicate input '{}'", field.name));
        }
    }
    let function = parse::translate(source, &manifest.inputs)?;
    let mut facts = Facts::default();
    facts.sites(source)?;
    facts.visit(&function.value)?;
    if facts.thresholds.len() != facts.comparisons.len()
        || facts.scales.len() != facts.products.len()
    {
        return Err("source operators and translated observations do not correspond".into());
    }
    let mut assumptions = vec!["Review input units, ranges and the absence of external state."];
    if !facts.thresholds.is_empty() {
        assumptions.push("Check which branch should include the exact threshold.");
    }
    if !facts.scales.is_empty() {
        assumptions.push("Check whether rounding down after widened multiplication is intended.");
    }
    Ok(Inspection {
        version: 1,
        target: "restricted_rust_inspection",
        release_authority: false,
        spec_sha256: digest(spec),
        source_sha256: digest(source),
        function: function.name,
        start_line: function.start_line,
        end_line: function.end_line,
        inputs: manifest.inputs,
        output_type: Type::U64,
        return_expression: function.value,
        dependencies: facts.dependencies.into_iter().collect(),
        thresholds: facts.thresholds,
        scales: facts.scales,
        // The accepted grammar has no mutation, reference or effectful call.
        mutations: Vec::new(),
        assumptions,
    })
}

#[derive(Default)]
struct Facts {
    dependencies: BTreeSet<String>,
    comparisons: Vec<LineColumn>,
    products: Vec<LineColumn>,
    thresholds: Vec<Threshold>,
    scales: Vec<Scale>,
}

impl Facts {
    // Only after the allowlist parser has consumed the whole source, recover
    // operator locations from the original tokens. The normalized replay text
    // loses comments and line breaks. Exclude the signature's return arrow.
    fn sites(&mut self, source: &[u8]) -> Result<(), String> {
        let text = std::str::from_utf8(source).map_err(|e| e.to_string())?;
        let tokens = text.parse::<TokenStream>().map_err(|e| e.to_string())?;
        let Some(TokenTree::Group(body)) = tokens.into_iter().last() else {
            return Err("missing function body".into());
        };
        self.positions(body.stream());
        // A single eager, conditional factor lowers to a pair of lazy scales.
        if matches!(body.stream().into_iter().next(), Some(TokenTree::Ident(id)) if id == "let") {
            let [site] = self.products.as_slice() else {
                return Err("expected one multiplication with a local factor".into());
            };
            self.products.push(*site);
        }
        Ok(())
    }

    fn positions(&mut self, tokens: TokenStream) {
        let mut tokens = tokens.into_iter().peekable();
        while let Some(token) = tokens.next() {
            match token {
                TokenTree::Group(group) => self.positions(group.stream()),
                TokenTree::Punct(p) if matches!(p.as_char(), '<' | '>' | '!' | '=') => {
                    // A joint second '=' distinguishes != and == from a negated
                    // flag and a local initializer, even without whitespace.
                    let paired = p.spacing() == Spacing::Joint
                        && matches!(tokens.peek(), Some(TokenTree::Punct(next)) if next.as_char() == '=');
                    if paired {
                        tokens.next();
                    }
                    if paired || matches!(p.as_char(), '<' | '>') {
                        self.comparisons.push(p.span().start());
                    }
                }
                TokenTree::Punct(p) if p.as_char() == '*' => self.products.push(p.span().start()),
                _ => {}
            }
        }
    }

    // The translator preserves source order for conditional operands.
    fn visit(&mut self, expr: &Expr) -> Result<(), String> {
        match expr {
            Expr::If(condition, yes, no) => {
                self.visit(condition)?;
                self.visit(yes)?;
                self.visit(no)?;
            }
            Expr::Ref(name) => {
                self.dependencies.insert(name.clone());
            }
            Expr::Bool(_) | Expr::U64(_) => {}
            Expr::Not(flag) if matches!(flag.as_ref(), Expr::Ref(_)) => self.visit(flag)?,
            Expr::Lt(..) | Expr::Le(..) | Expr::Eq(..) | Expr::Not(_) => {
                let (input, operator, value) =
                    comparison(expr).ok_or("unsupported comparison shape")?;
                let site = self
                    .comparisons
                    .get(self.thresholds.len())
                    .ok_or("missing comparison location")?;
                self.dependencies.insert(input.to_owned());
                self.thresholds.push(Threshold {
                    input: input.to_owned(),
                    operator,
                    value,
                    boundaries: [value.checked_sub(1), Some(value), value.checked_add(1)]
                        .into_iter()
                        .flatten()
                        .collect(),
                    line: site.line,
                    column: site.column + 1,
                });
            }
            Expr::Narrow(fraction) => {
                let site = self
                    .products
                    .get(self.scales.len())
                    .ok_or("missing multiplication location")?;
                let scale = scale(fraction, *site).ok_or("unsupported scale shape")?;
                self.dependencies.insert(scale.input.clone());
                self.scales.push(scale);
            }
            _ => return Err("unsupported translated expression for inspection".into()),
        }
        Ok(())
    }
}

// The IR has no >, >= or !=. Recover their source spellings from the
// operand order and the negated equality introduced by the translator.
fn comparison(expr: &Expr) -> Option<(&str, &'static str, u64)> {
    let (left, right, direct, reversed) = match expr {
        Expr::Lt(left, right) => (left, right, "<", Some(">")),
        Expr::Le(left, right) => (left, right, "<=", Some(">=")),
        Expr::Eq(left, right) => (left, right, "==", None),
        Expr::Not(inner) => match inner.as_ref() {
            Expr::Eq(left, right) => (left, right, "!=", None),
            _ => return None,
        },
        _ => return None,
    };
    match (left.as_ref(), right.as_ref()) {
        (Expr::Ref(name), Expr::U64(value)) => Some((name, direct, *value)),
        (Expr::U64(value), Expr::Ref(name)) => Some((name, reversed?, *value)),
        _ => None,
    }
}

fn scale(fraction: &Expr, site: LineColumn) -> Option<Scale> {
    let Expr::Div(product, divisor) = fraction else {
        return None;
    };
    let Expr::Mul(wide, factor) = &**product else {
        return None;
    };
    let Expr::Wide(arg) = &**wide else {
        return None;
    };
    let Expr::Ref(input) = &**arg else {
        return None;
    };
    if *divisor == 0 || factor > divisor {
        return None;
    }
    let maximum = u128::from(u64::MAX) * u128::from(*factor) / u128::from(*divisor);
    Some(Scale {
        input: input.clone(),
        factor: *factor,
        divisor: *divisor,
        first_positive: (*factor > 0).then(|| divisor.div_ceil(*factor)),
        maximum: maximum.try_into().ok()?,
        line: site.line,
        column: site.column + 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: &[u8] = include_bytes!("../../../examples/fees/spec.json");
    const AFTER: &[u8] = include_bytes!("../../../examples/fees/after.rs");

    #[test]
    fn one_local_factor_maps_both_alternatives_to_the_same_operator() {
        let result = inspect(SPEC, AFTER).unwrap();
        assert_eq!(result.function, "fee_cents");
        assert_eq!((result.start_line, result.end_line), (1, 8));
        assert_eq!(result.source_sha256, digest(AFTER));
        assert_eq!(result.spec_sha256, digest(SPEC));
        assert_eq!(
            result.dependencies,
            ["amount", "enterprise", "monthly_volume"]
        );
        assert_eq!(result.output_type, Type::U64);
        assert!(!result.release_authority && result.mutations.is_empty());
        let [yes, no] = result.scales.as_slice() else {
            panic!()
        };
        assert_eq!((yes.factor, no.factor, yes.divisor), (250, 290, 10000));
        assert_eq!(
            (yes.first_positive, no.first_positive),
            (Some(40), Some(35))
        );
        assert_eq!((yes.line, yes.column), (no.line, no.column));
        assert_eq!(yes.line, 7);
        assert_eq!(yes.maximum, u64::MAX / 40);
        let branch = &result.thresholds[0];
        assert_eq!(branch.operator, ">");
        assert_eq!(branch.input, "monthly_volume");
        assert_eq!(branch.boundaries, [99_999_999, 100_000_000, 100_000_001]);
    }

    #[test]
    fn nested_conditions_keep_original_positions_and_branch_order() {
        let source = include_str!("../../../examples/fees/branches.rs");
        let result = inspect(SPEC, source.as_bytes()).unwrap();
        let [outer, inner] = result.thresholds.as_slice() else {
            panic!()
        };
        assert_eq!((outer.line, inner.line), (2, 4));
        assert_eq!((inner.operator, inner.value), (">=", 40));
        for t in [outer, inner] {
            let line = source.lines().nth(t.line - 1).unwrap();
            assert!(line[t.column - 1..].starts_with(t.operator));
        }
        assert_eq!(result.scales.len(), 2);
        assert_eq!((result.scales[0].line, result.scales[1].line), (5, 10));
        for s in result.scales {
            let line = source.lines().nth(s.line - 1).unwrap();
            assert!(line[s.column - 1..].starts_with('*'));
        }
    }

    #[test]
    fn boundaries_do_not_wrap_or_treat_comments_as_operators() {
        let source = br#"pub fn f(_amount: u64, monthly_volume: u64, _enterprise: bool) -> u64 {
            // > >= *
            if _amount >= 18446744073709551615 {
                ((u128::from(_amount) * 0) / 1) as u64
            } else if monthly_volume > 0 {
                ((u128::from(_amount) * 18446744073709551615) / 18446744073709551615) as u64
            } else { _amount }
        }"#;
        let result = inspect(SPEC, source).unwrap();
        assert_eq!(result.thresholds[0].boundaries, [u64::MAX - 1, u64::MAX]);
        assert_eq!(result.thresholds[1].boundaries, [0, 1]);
        assert_eq!(result.dependencies, ["amount", "monthly_volume"]);
        assert_eq!(result.inputs.len(), 3);
        assert_eq!(result.scales[0].first_positive, None);
        assert_eq!(result.scales[0].maximum, 0);
        assert_eq!(result.scales[1].maximum, u64::MAX);
        assert_eq!(result.scales[1].first_positive, Some(1));
        assert_eq!(
            serde_json::to_value(result).unwrap()["release_authority"],
            false
        );
    }

    #[test]
    fn reject_unsupported_sources_and_ambiguous_interfaces() {
        let bad = include_bytes!("../../../examples/fees/unsupported.rs");
        assert!(inspect(SPEC, bad).unwrap_err().starts_with("3:"));
        assert!(inspect(b"{}", AFTER).is_err());
        let mut spec: serde_json::Value = serde_json::from_slice(SPEC).unwrap();
        spec["inputs"][1]["name"] = "amount".into();
        let duplicate = serde_json::to_vec(&spec).unwrap();
        assert!(inspect(&duplicate, AFTER)
            .unwrap_err()
            .contains("duplicate"));
    }
}
