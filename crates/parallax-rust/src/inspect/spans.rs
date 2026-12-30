//! Locate physical source expressions, including branches that disappear or
//! duplicate during lowering. The restricted translator remains the only gate.

use proc_macro2::{LineColumn, Span};
use serde::Serialize;
use syn::{spanned::Spanned, BinOp, Block, Expr, ItemFn, Stmt};

use super::{inspect, Inspection};

/// Version 2 adds the source expression list to the v1 inspection fields.
#[derive(Debug, Serialize)]
pub struct SpannedInspection {
    #[serde(flatten)]
    pub inspection: Inspection,
    pub expressions: Vec<Expression>,
}

/// An original source expression in preorder. Indices are local to this report.
#[derive(Debug, Serialize)]
pub struct Expression {
    pub id: usize,
    pub kind: &'static str,
    pub span: SourceSpan,
    /// Enclosing conditions from outermost to innermost, including lazy RHSs.
    pub guards: Vec<Guard>,
    /// Index of the arithmetic boundary in the top-level thresholds list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threshold_index: Option<usize>,
    /// Two scales can share a single product when the factor is a local.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scale_indices: Vec<usize>,
}

/// Evaluating this expression requires the referenced condition to have the
/// indicated Boolean value. The conjunction has not been checked for feasibility.
#[derive(Clone, Debug, Serialize)]
pub struct Guard {
    pub condition: usize,
    pub required: bool,
}

/// Half-open interval in the exact source identified by source_sha256.
#[derive(Debug, Serialize)]
pub struct SourceSpan {
    pub start: Position,
    pub end: Position,
}

/// Lines and columns start at one. UTF-8 byte offsets start at zero.
#[derive(Debug, Serialize)]
pub struct Position {
    pub line: usize,
    pub column: usize,
    pub byte: usize,
}

impl Position {
    fn new(pos: LineColumn, byte: usize) -> Self {
        Self {
            line: pos.line,
            column: pos.column + 1,
            byte,
        }
    }
}

/// Recover spans after successful v1 validation. No new syntax, evidence or
/// release decision can be introduced by this second, syntax-only traversal.
pub fn inspect_with_spans(spec: &[u8], source: &[u8]) -> Result<SpannedInspection, String> {
    let mut inspection = inspect(spec, source)?;
    let text = std::str::from_utf8(source).map_err(|e| e.to_string())?;
    let function: ItemFn = syn::parse_str(text).map_err(|e| e.to_string())?;
    let mut walker = Walker {
        inspection: &inspection,
        expressions: Vec::new(),
        guards: Vec::new(),
        thresholds: 0,
        scales: 0,
    };
    walker.statements(&function.block)?;
    if walker.thresholds != inspection.thresholds.len() || walker.scales != inspection.scales.len()
    {
        return Err("source spans do not account for all inspection sites".into());
    }
    let expressions = walker.expressions;
    inspection.version = 2;
    Ok(SpannedInspection {
        inspection,
        expressions,
    })
}

struct Walker<'a> {
    inspection: &'a Inspection,
    expressions: Vec<Expression>,
    guards: Vec<Guard>,
    thresholds: usize,
    scales: usize,
}

impl Walker<'_> {
    fn record(&mut self, kind: &'static str, span: Span) -> usize {
        let id = self.expressions.len();
        let bytes = span.byte_range();
        self.expressions.push(Expression {
            id,
            kind,
            span: SourceSpan {
                start: Position::new(span.start(), bytes.start),
                end: Position::new(span.end(), bytes.end),
            },
            guards: self.guards.clone(),
            threshold_index: None,
            scale_indices: Vec::new(),
        });
        id
    }

    fn statements(&mut self, block: &Block) -> Result<(), String> {
        for stmt in &block.stmts {
            let expr = match stmt {
                Stmt::Local(local) => &local.init.as_ref().ok_or("missing factor")?.expr,
                Stmt::Expr(expr, _) => expr,
                _ => return Err("unexpected statement in validated source".into()),
            };
            self.expression(expr)?;
        }
        Ok(())
    }

    fn block(&mut self, block: &Block) -> Result<(), String> {
        self.record("block", block.span());
        self.statements(block)
    }

    fn expression(&mut self, expr: &Expr) -> Result<usize, String> {
        let id = self.expressions.len();
        match expr {
            Expr::If(branch) => {
                self.record("if", expr.span());
                let condition = self.expression(&branch.cond)?;
                self.guards.push(Guard {
                    condition,
                    required: true,
                });
                self.block(&branch.then_branch)?;
                self.guards.pop();
                self.guards.push(Guard {
                    condition,
                    required: false,
                });
                let (_, otherwise) = branch.else_branch.as_ref().ok_or("missing else")?;
                self.expression(otherwise)?;
                self.guards.pop();
            }
            Expr::Block(block) => self.block(&block.block)?,
            Expr::Unary(unary) if matches!(unary.op, syn::UnOp::Not(_)) => {
                self.record("not", expr.span());
                self.expression(&unary.expr)?;
            }
            Expr::Binary(binary) => {
                let kind = match &binary.op {
                    BinOp::And(_) => "and",
                    BinOp::Or(_) => "or",
                    op if comparison_operator(op).is_some() => "comparison",
                    BinOp::Mul(_) => "multiply",
                    BinOp::Div(_) => "divide",
                    _ => return Err("unexpected operator in validated source".into()),
                };
                self.record(kind, expr.span());
                self.link(id, &binary.op)?;
                let left = self.expression(&binary.left)?;
                if matches!(binary.op, BinOp::And(_) | BinOp::Or(_)) {
                    self.guards.push(Guard {
                        condition: left,
                        required: matches!(binary.op, BinOp::And(_)),
                    });
                    self.expression(&binary.right)?;
                    self.guards.pop();
                } else {
                    self.expression(&binary.right)?;
                }
            }
            Expr::Call(call) => {
                self.record("widen", expr.span());
                self.expression(&call.func)?;
                for arg in &call.args {
                    self.expression(arg)?;
                }
            }
            Expr::Cast(cast) => {
                self.record("cast", expr.span());
                self.expression(&cast.expr)?;
            }
            Expr::Paren(group) => {
                self.record("parenthesized", expr.span());
                self.expression(&group.expr)?;
            }
            Expr::Lit(_) => {
                self.record("literal", expr.span());
            }
            Expr::Path(path) => {
                let kind = if path.path.segments.len() == 1 {
                    "reference"
                } else {
                    "conversion_path"
                };
                self.record(kind, expr.span());
            }
            _ => return Err("unexpected expression in validated source".into()),
        }
        Ok(id)
    }

    // A location match prevents accidental association by value when separate
    // branches contain identical thresholds or scaling factors.
    fn link(&mut self, id: usize, op: &BinOp) -> Result<(), String> {
        let site = op.span().start();
        let matches = |line, column| (line, column) == (site.line, site.column + 1);
        match (op, comparison_operator(op)) {
            (_, Some(operator)) => {
                let fact = self
                    .inspection
                    .thresholds
                    .get(self.thresholds)
                    .ok_or("missing threshold")?;
                if !matches(fact.line, fact.column) || fact.operator != operator {
                    return Err("threshold operator or position mismatch".into());
                }
                self.expressions[id].threshold_index = Some(self.thresholds);
                self.thresholds += 1;
            }
            (BinOp::Mul(_), _) => {
                let indices = &mut self.expressions[id].scale_indices;
                for fact in &self.inspection.scales[self.scales..] {
                    if !matches(fact.line, fact.column) {
                        break;
                    }
                    indices.push(self.scales);
                    self.scales += 1;
                }
                if indices.is_empty() {
                    return Err("scale position mismatch".into());
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn comparison_operator(op: &BinOp) -> Option<&'static str> {
    Some(match op {
        BinOp::Gt(_) => ">",
        BinOp::Ge(_) => ">=",
        BinOp::Lt(_) => "<",
        BinOp::Le(_) => "<=",
        BinOp::Eq(_) => "==",
        BinOp::Ne(_) => "!=",
        _ => return None,
    })
}
