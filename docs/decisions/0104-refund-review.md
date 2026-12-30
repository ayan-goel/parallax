# 0104 · Connect state review, advice and concrete payment histories

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#5k--outstanding-retries-and-receipt-retirement)

## Context and decision

A [split or repair result](0092-state-advice.md) can reproduce a single solver example. A payment reviewer also needs the first changed behavior, observed movement of money and the final verification of the edited model. Exercise those questions together in an [offline walkthrough](../refund-review.md) using one committed revision and the same selected policy throughout.

Require exact claim accounting, including both generated goals, and match all changed dependency IDs. Audit the recorded proposal. Use the actual proposed replacement for both histories and independent verification. Never substitute the reference model for a supplied proposal. Enforce the example's journal isolation separately because an unused read need not affect model outputs. Archive three comparable revisions and require fresh replay with the expected regression and fix.

## Scope and compatibility

Default to a deterministic synthetic response. A separate recording can be checked offline. Keep all outputs private and refuse an existing destination. Preserve all CLI formats and historical benchmark inventories. The extra audits cost additional solver work. No hosted actions, new provider, automatic approval or new runtime dependency beyond the existing demo tools.

## Validation

Run `python3 -B -m unittest discover -s tools -p 'test_state_review.py'` and the guide with temporary and retained storage. The tests reject missing approvals, dropped claims, a payment at the wrong time with unchanged total, a second credit, an operational read of the journal and an incomplete or unrelated fix.
