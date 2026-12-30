//! Signed inputs and outputs retain their raw bits. Bias only intermediate
//! values so the engine's unsigned order and checked arithmetic stay exact.
use parallax_engine::ir::Expr::{self, *};

const SIGN: u64 = 1 << 63;

fn lower_half(bits: Expr) -> Expr {
    Lt(bits.into(), U64(SIGN).into())
}

// Swapping halves is its own inverse. In signed order MIN maps to zero,
// zero maps to 2^63 and MAX maps to u64::MAX.
pub(super) fn ordered(bits: Expr, signed: bool) -> Expr {
    if !signed {
        return bits;
    }
    If(
        lower_half(bits.clone()).into(),
        Add(bits.clone().into(), U64(SIGN).into()).into(),
        Sub(bits.into(), U64(SIGN).into()).into(),
    )
}

pub(super) struct Return {
    pub ok: Expr,
    pub error: Expr,
    pub bits: Expr,
}

impl Return {
    pub fn branch(test: Expr, yes: Self, no: Self) -> Self {
        Self {
            error: If(test.clone().into(), yes.error.into(), no.error.into()),
            ok: If(test.clone().into(), yes.ok.into(), no.ok.into()),
            bits: If(test.into(), yes.bits.into(), no.bits.into()),
        }
    }

    pub fn checked(left: Expr, right: Expr, signed: bool, subtract: bool, error: u64) -> Self {
        let start = ordered(left, signed);
        let op = |value: Expr, sub: bool| {
            if sub {
                Sub(start.clone().into(), value.into())
            } else {
                Add(start.clone().into(), value.into())
            }
        };
        // A negative delta reverses the operation. MAX - bits + 1 gives its
        // unsigned magnitude even at i64::MIN. Only the selected arm is live.
        let result = if signed {
            let magnitude = Add(
                Sub(U64(u64::MAX).into(), right.clone().into()).into(),
                U64(1).into(),
            );
            If(
                lower_half(right.clone()).into(),
                op(right, subtract).into(),
                op(magnitude, !subtract).into(),
            )
        } else {
            op(right, subtract)
        };
        let ok = Defined(result.clone().into());
        Self {
            error: If(ok.clone().into(), U64(0).into(), U64(error).into()),
            bits: If(
                ok.clone().into(),
                ordered(result, signed).into(),
                U64(0).into(),
            ),
            ok,
        }
    }
}
