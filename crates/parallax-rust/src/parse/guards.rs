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
        let extended = self.grammar == Grammar::Guards;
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
        let extended = self.grammar == Grammar::Guards;
        let flag = if extended && stream.peek(Token![!]) {
            stream.parse::<Token![!]>()?;
            // On integers Rust's ! is a bitwise complement, outside this grammar.
            Expr::Not(Box::new(self.arg(stream, Type::Bool)?))
        } else {
            let id = name(&stream.fork())?;
            if self.find(&id).is_some_and(|field| field.ty == Type::U64) {
                return self.comparison(stream);
            }
            self.arg(stream, Type::Bool)?
        };
        // Model Boolean operators are strict. Only the selected branch of If
        // may evaluate the right operand of a Rust short-circuit operator.
        let (yes, no) = if stream.peek(Token![&&]) {
            stream.parse::<Token![&&]>()?;
            (self.comparison(stream)?, Expr::Bool(false))
        } else if extended && stream.peek(Token![||]) {
            stream.parse::<Token![||]>()?;
            (Expr::Bool(true), self.comparison(stream)?)
        } else {
            return Ok(flag);
        };
        Ok(Expr::If(Box::new(flag), Box::new(yes), Box::new(no)))
    }
}
