//! Typed, bounded predicates for both return branches and conditional factors.

use super::{name, number, Grammar, Inputs};
use parallax_engine::ir::{Expr, Type};
use syn::{parse::ParseStream, spanned::Spanned, BinOp, Error, Result, Token};

impl Inputs<'_> {
    fn comparison(&self, stream: ParseStream) -> Result<Expr> {
        let input = Box::new(self.arg(stream, Type::U64)?);
        let op: BinOp = stream.parse()?;
        let threshold = Box::new(Expr::U64(number(stream)?));
        // Never add or subtract one to express an inclusive endpoint.
        let extended = self.grammar != Grammar::Branches;
        match op {
            BinOp::Gt(_) => Ok(Expr::Lt(threshold, input)),
            BinOp::Ge(_) => Ok(Expr::Le(threshold, input)),
            BinOp::Lt(_) if extended => Ok(Expr::Lt(input, threshold)),
            BinOp::Le(_) if extended => Ok(Expr::Le(input, threshold)),
            BinOp::Eq(_) if extended => Ok(Expr::Eq(input, threshold)),
            BinOp::Ne(_) if extended => Ok(Expr::Not(Box::new(Expr::Eq(input, threshold)))),
            _ => Err(Error::new(op.span(), "unsupported unsigned comparison")),
        }
    }

    pub(super) fn test(&self, stream: ParseStream) -> Result<Expr> {
        let extended = self.grammar != Grammar::Branches;
        let mut left = if extended && stream.peek(Token![!]) {
            stream.parse::<Token![!]>()?;
            // On integers Rust's ! is a bitwise complement, outside this grammar.
            Expr::Not(Box::new(self.arg(stream, Type::Bool)?))
        } else {
            let id = name(&stream.fork())?;
            if self.find(&id).is_some_and(|field| field.ty == Type::U64) {
                let comparison = self.comparison(stream)?;
                if self.grammar != Grammar::Chains {
                    return Ok(comparison);
                }
                comparison
            } else {
                self.arg(stream, Type::Bool)?
            }
        };
        // Keep one operator throughout the chain. A mixed chain would need
        // precedence handling and must not silently inherit a left fold.
        let conjunction = stream.peek(Token![&&]);
        if !(conjunction || extended && stream.peek(Token![||])) {
            return Ok(left);
        }
        // Bound generated conditional depth independently of nested return
        // branches. Earlier frontend versions admit just one lazy operand.
        let limit = if self.grammar == Grammar::Chains {
            4
        } else {
            2
        };
        for _ in 1..limit {
            let (yes, no) = if conjunction && stream.peek(Token![&&]) {
                stream.parse::<Token![&&]>()?;
                (self.comparison(stream)?, Expr::Bool(false))
            } else if !conjunction && stream.peek(Token![||]) {
                stream.parse::<Token![||]>()?;
                (Expr::Bool(true), self.comparison(stream)?)
            } else {
                break;
            };
            // Model Boolean operators are strict. An If evaluates the next
            // comparison only when the entire prefix requires it.
            left = Expr::If(Box::new(left), Box::new(yes), Box::new(no));
        }
        if self.grammar == Grammar::Chains {
            if (conjunction && stream.peek(Token![||])) || (!conjunction && stream.peek(Token![&&]))
            {
                return Err(stream.error("mixed && and || in a single guard are unsupported"));
            }
            if stream.peek(Token![&&]) || stream.peek(Token![||]) {
                return Err(stream.error("more than four terms in a guard"));
            }
        }
        Ok(left)
    }
}
