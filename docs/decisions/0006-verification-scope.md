# 0006 · Verify intentional changes across industries

**Historical · 2026-12-29** · [Product contract](../../SPEC.md#1-product)

[Decision 0008](0008-finance.md) supersedes the earlier migration and layout.

The durable choice is to verify each approved claim. Equivalence outside the allowed region, correct behavior inside it and independent global invariants are three distinct obligations. This avoids rejecting an intentional feature change or missing a regression in unrelated behavior.
