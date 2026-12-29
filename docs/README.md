# Vergil engineering guide

[The specification](../SPEC.md) owns the requirements, delivery order and acceptance criteria.

- [Architecture](architecture.md) explains component responsibilities and trust boundaries.
- [Codex review](agents.md) explains authentication, data flow and draft-only results.
- [Development](development.md) covers tools, tests and documentation.
- [Model and report v1](model-format.md) specifies operators, checks and evidence.
- [Merchant fees](fees.md) defines the financial example and boundary cases.
- [Evaluation](evaluation.md) defines metrics and evidence quality.
- [Milestone 0](milestone-0.md) records the reset and release decision tests.

## Decision register

| Record | Status |
| --- | --- |
| [0006 · Intentional change](decisions/0006-verification-scope.md) | Change semantics retained. Migration superseded by 0008. |
| [0007 · Repository structure](decisions/0007-repository-structure.md) | Documentation conventions retained. Layout superseded by 0008. |
| [0008 · Financial verification](decisions/0008-finance.md) | Accepted workspace and roadmap |
| [0009 · Checked models and evidence](decisions/0009-model-evidence.md) | Accepted model semantics and report v1 |
| [0010 · Commands and Codex review](decisions/0010-cli-and-review.md) | Accepted command boundaries and first agent |

Record the next decision under `docs/decisions/`. Document context, alternatives, tradeoffs, migration and validation. Update this register, the affected guide and the spec in the same change.
