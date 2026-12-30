# 0113 · Compare fallible integer methods in closed Rust units

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and choice

The ordinary comparison has one unsigned output per revision. A debit can return zero successfully or fail. Mapping both outcomes to one integer loses that distinction. Add [compare-results](../fallible-rust.md) with a success bit and a payload per revision. Keep ordinary evidence and compiler selection unchanged. A generic syntax allowlist admits new names and method bodies without new source profiles. It rejects imports, macros, extra items and unknown calls. Accept one local trait or an inherent implementation to avoid relying on project-wide method resolution.

## Arithmetic and evidence

Represent an i64 by its exact bits. Swapping the two halves of the u64 interval maps signed order onto unsigned order. For addition, translate the left operand to that ordered representation and add a nonnegative right operand or subtract the magnitude of a negative operand. For subtraction reverse those operations. For a negative operand with bits b, the magnitude is (u64::MAX − b) + 1, including i64::MIN. The selected unsigned operation is defined exactly when the signed result fits. Swap halves again on success. Inactive payloads are zero.

Keep both solver queries per conclusive claim. A closed grammar, normalized integer arrays and the existing restricted compiler driver limit the native replay. A model result cannot bypass failed compilation or disagreement. Reissue saved queries and check additional fresh observations on audit. Neither diagnostic grants release authority. No existing target, flag, version or dependency changes.

## Review and validation

An independent reviewer under [0018](0018-delegated-review.md) approved the three debit and two adjustment requirements at revision 1 without seeing the translator. Debit accepts zero and exact depletion. Adjustment uses a widened reference sum and sign comparison, covering mixed signs and both overflow directions. Both compare tag and payload on the full domain.

Run the [worked examples](../fallible-rust.md), `cargo test --locked -p parallax-rust --lib fallible` and `cargo test --locked -p parallax-cli --test fallible`. Compare boundary pairs with direct Rust and compiled methods. Require failure on a changed equality guard, stale inputs, edited evidence, unsupported syntax, missing tools, unapproved claims and zero budget.
