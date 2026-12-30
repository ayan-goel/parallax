//! The model supplies observations, while the spec owns the input domain and claims.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Type {
    Bool,
    U64,
    U128,
}

impl Type {
    pub(crate) fn max(self) -> u128 {
        match self {
            Self::U64 => u64::MAX.into(),
            Self::U128 => u128::MAX,
            Self::Bool => unreachable!("only checked numeric nodes have an upper bound"),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: Type,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub name: String,
    pub value: Expr,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub version: u32,
    pub bindings: Vec<Binding>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Specification {
    pub version: u32,
    pub scope: String,
    pub inputs: Vec<Field>,
    pub outputs: Vec<Field>,
    #[serde(default)]
    pub definitions: Vec<Binding>,
    pub requirements: Vec<Requirement>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    pub id: String,
    pub revision: u32,
    pub description: String,
    pub required: bool,
    pub approved: bool,
    #[serde(default = "always")]
    pub when: Expr,
    pub assert: Expr,
}

fn always() -> Expr {
    Expr::Bool(true)
}

/// Literal factors and divisors keep arithmetic quantifier-free and linear.
/// A widening cast is explicit so overflow before a cast remains observable.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Expr {
    Ref(String),
    Bool(bool),
    U64(u64),
    Wide(Box<Expr>),
    Narrow(Box<Expr>),
    Defined(Box<Expr>),
    Not(Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Eq(Box<Expr>, Box<Expr>),
    Lt(Box<Expr>, Box<Expr>),
    Le(Box<Expr>, Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
    Sub(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, u64),
    Div(Box<Expr>, u64),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
}

// Instructions refer only to earlier nodes. This keeps replay linear in model size
// even when a named value appears in many different obligations.
pub(crate) type Id = usize;

#[derive(Debug, Clone, Copy)]
pub(crate) enum Op {
    Input(usize),
    Bool(bool),
    U64(u64),
    Wide(Id),
    Narrow(Id),
    Defined(Id),
    Not(Id),
    And(Id, Id),
    Or(Id, Id),
    Eq(Id, Id),
    Lt(Id, Id),
    Le(Id, Id),
    Add(Id, Id),
    Sub(Id, Id),
    Mul(Id, u64),
    Div(Id, u64),
    If(Id, Id, Id),
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Node {
    pub ty: Type,
    pub op: Op,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Goal {
    pub when: Id,
    pub assertion: Id,
}

#[derive(Debug)]
pub(crate) struct Program {
    pub nodes: Vec<Node>,
    pub outputs: Vec<Id>,
    pub goals: Vec<Goal>,
}
