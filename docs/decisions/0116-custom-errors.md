# 0116 · Preserve custom error codes in Result comparisons

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and decision

The [transfer example](../fallible-rust.md#distinguish-custom-errors) has two distinct failure reasons with identical payload and success fields. Require a local public enum with explicit, unique positive byte discriminants. Reserve zero for success. This avoids inferring codes from declaration order or platform-sized layout. The policy supplies the meaning of each code. Reject payload-bearing variants, renumbered interfaces and unresolved types.

The model propagates the selected code on explicit errors, checked arithmetic failures, helper returns and conditional paths. The compiled bridge independently reads the Rust discriminant. Require both extra manifest fields and the complete observed tuple. Preserve the original mapping and all calls when auditing v3. Older v1 and v2 comparisons still use unit errors and the original harness text. No new dependency or migration.

## Validation

Independent review under [0018](0018-delegated-review.md) approved SEND-01 through SEND-03 at revision 1. The reviewer checked the zero and excess partition, exact depletion and inactive fields independently of the implementation. Run the transfer example and focused library, CLI and Git fallible tests. Changing only the zero error must refute only SEND-03. Require six replayed queries, unchanged v1 and v2 audits and rejection of edited code maps.
