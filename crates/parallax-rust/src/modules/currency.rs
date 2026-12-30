//! Read the actual classification arms and scaling operators at the selected
//! module revision. Neither an ISO table nor the expected output picks a scale.
use super::source::{require, tokens, Module};
use syn::{Block, Expr, ImplItemFn, Pat, Stmt};

pub(super) fn tail(block: &Block) -> Result<&Expr, String> {
    match block.stmts.as_slice() {
        [Stmt::Expr(e, None)] => Ok(e),
        _ => Err("expected a single branch value".into()),
    }
}

fn membership(method: &ImplItemFn, currency: &str) -> Result<bool, String> {
    let Expr::Match(m) = tail(&method.block)? else {
        return Err("expected currency match".into());
    };
    require(tokens(&m.expr) == "self", "different currency receiver")?;
    let mut found = None;
    for arm in &m.arms {
        require(arm.guard.is_none(), "guarded currency arm")?;
        let flag = match tokens(&arm.body).as_str() {
            "true" | "{ true }" => true,
            "false" | "{ false }" => false,
            _ => return Err("expected literal membership flag".into()),
        };
        let mut visit = |p: &Pat| -> Result<(), String> {
            let Pat::Path(path) = p else {
                return Err("expected explicit currency variant".into());
            };
            let name = tokens(&path.path);
            let code = name
                .strip_prefix("Self :: ")
                .ok_or("unexpected variant path")?;
            if code == currency && found.replace(flag).is_some() {
                return Err("ambiguous currency".into());
            }
            Ok(())
        };
        if let Pat::Or(set) = &arm.pat {
            for p in &set.cases {
                visit(p)?;
            }
        } else {
            visit(&arm.pat)?;
        }
    }
    found.ok_or_else(|| "unclassified currency".into())
}

#[derive(Clone, Copy)]
pub(super) struct Flags {
    zero: bool,
    three: bool,
}

impl Flags {
    pub fn read(module: &mut Module, code: &str) -> Result<Self, String> {
        let zero = membership(
            module.method("Currency", None, "is_zero_decimal_currency")?,
            code,
        )?;
        let three = membership(
            module.method("Currency", None, "is_three_decimal_currency")?,
            code,
        )?;
        Ok(Self { zero, three })
    }

    pub fn branch<'a>(&self, expr: &'a Expr) -> Result<&'a Expr, String> {
        let Expr::If(first) = expr else {
            return Err("missing zero-decimal branch".into());
        };
        let Some((_, second)) = &first.else_branch else {
            return Err("missing currency fallback".into());
        };
        let Expr::If(second) = second.as_ref() else {
            return Err("missing three-decimal branch".into());
        };
        let Some((_, fallback)) = &second.else_branch else {
            return Err("missing fallback".into());
        };
        let Expr::Block(fallback) = fallback.as_ref() else {
            return Err("expected fallback block".into());
        };
        require(
            tokens(&first.cond) == "currency . is_zero_decimal_currency ()"
                && tokens(&second.cond) == "currency . is_three_decimal_currency ()",
            "unrecognized currency predicate",
        )?;
        tail(if self.zero {
            &first.then_branch
        } else if self.three {
            &second.then_branch
        } else {
            &fallback.block
        })
    }

    pub fn scale(&self, method: &ImplItemFn, divide: bool) -> Result<i64, String> {
        let branch = self.branch(local(method, 1, "amount")?)?;
        if tokens(branch) == "amount_decimal" {
            return Ok(1);
        }
        let Expr::Binary(b) = branch else {
            return Err("expected scale operation".into());
        };
        require(
            tokens(&b.left) == "amount_decimal" && tokens(&b.op) == if divide { "/" } else { "*" },
            "unexpected scale expression",
        )?;
        let Expr::Call(c) = b.right.as_ref() else {
            return Err("missing decimal conversion".into());
        };
        require(
            tokens(&c.func) == "Decimal :: from" && c.args.len() == 1,
            "unsupported factor",
        )?;
        let factor = tokens(&c.args[0])
            .parse::<i64>()
            .map_err(|_| "expected integer factor")?;
        require(factor > 0, "invalid scale")?;
        Ok(factor)
    }
}

pub(super) fn local<'a>(f: &'a ImplItemFn, index: usize, name: &str) -> Result<&'a Expr, String> {
    let Some(Stmt::Local(bind)) = f.block.stmts.get(index) else {
        return Err("expected local".into());
    };
    require(tokens(&bind.pat) == name, "unexpected binding")?;
    Ok(&bind.init.as_ref().ok_or("missing initializer")?.expr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_only_the_literal_branch_and_preserve_its_direction() {
        let method: syn::ImplItemFn = syn::parse_quote! {
            fn translate(){
                let amount_decimal=start;
                let amount = if currency.is_zero_decimal_currency(){amount_decimal}
                    else if currency.is_three_decimal_currency(){amount_decimal / Decimal::from(1000)}
                    else{amount_decimal / Decimal::from(100)};
                Ok(amount)
            }
        };
        for (zero, three, scale) in [(true, false, 1), (false, true, 1000), (false, false, 100)] {
            let flags = Flags { zero, three };
            assert_eq!(flags.scale(&method, true).unwrap(), scale);
            assert_eq!(flags.scale(&method, false).is_ok(), zero);
        }
    }

    #[test]
    fn unmatched_or_ambiguous_variants_never_default_to_false() {
        let method: syn::ImplItemFn = syn::parse_quote! {
            fn group(self)->bool {match self {Self::A|Self::B=>true,Self::B|Self::C=>false}}
        };
        assert!(membership(&method, "A").unwrap());
        assert!(!membership(&method, "C").unwrap());
        assert!(membership(&method, "B").is_err());
        assert!(membership(&method, "D").is_err());
    }
}
