# 0129 · Show current behavior beside saved decisions

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

A code example tells a user what happened. The decision record tells them what the team expects. A reviewer can reasonably ask a question before a change exists. Forcing them to search the rulebook separately risks missing a requirement on the same input.

## Matching and tradeoffs

Use the scoped observation and exact executable condition. Never search prose for a supposed requirement. A linked rule must be active in the selected project, outside the browser playground, with the same language, operation, path, unit and scenario. A concrete example can match exact inputs in any key order or a limit whose domain includes every parameter. Show whether that particular result agrees with the expected outcome. Link directly to the rule so a reader can see the full scope, author, reason, time and snapshot status.

For an upper-bound question, link only a rule with the same field and domain. The example accompanying a general claim cannot establish approval for that claim. Display active policy separately from the evidence label. Unsupported questions remain unanswered. Editing the question clears the previous answer. Inputs that could not be represented have no exact-result action.

This extends [0127](0127-snapshot-health.md) and [0128](0128-partial-observations.md). Conservative equality can miss logically equivalent policies. Equivalence of differently encoded domains is outside this interface. Legacy snapshots without language metadata belong to the original TypeScript adapter. No policy migration or new proof authority is implied.

## Validation

From [app](../../app/README.md) run `npm test` and `npm run build`. Check matching and mismatched inputs, languages, units, scenarios, limits and inactive proposals. In the sample, require Declined at 500 for transfer, ask about 500 and follow the link. Verify the amount remains readable on a phone, a question about another amount cannot inherit the answer and the full rule opens on desktop.
