# 0109 · Specialize published percentage constructor results

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and decision

The [amount profile](0108-amount-specialization.md) requires success for all selected conversions. The [published percentage cases](../module-profiles.md#published-percentage-constructor-cases) also require rejection of several inputs. Discarding an error or mapping it to numeric zero would miss part of the contract.

Check the result alias, context type, propagation, constructor arms and getter on the pinned source. Recover the inclusive range, separator, last-part selection, trailing character removal and inclusive precision comparison. Specialize each public direct call with its const precision. Compare the success and error flags separately and retain the entire binary64 representation for successful values.

## Scope and compatibility

An independent reviewer confirmed six success and four error cases against the upstream tests and approved the revision 1 manifest. Preserve the module v1 format, use the existing finite model adapter and link the unchanged upstream libraries separately for observations. No Serde, error message formatting or percentage-of-amount calculation is inferred from the constructor results. No additional dependencies.

## Validation

Run the documented example and `cargo test --locked -p parallax-rust --lib modules::`. Require exact native agreement, twenty replayed solver answers, a distinct error tag, rejection of unsupported bounds and failed checks for changed observations or exhausted budgets.
