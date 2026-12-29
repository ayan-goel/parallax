# 0008 · Start with financial infrastructure

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#2-current-implementation)

[Decision 0011](0011-diffstone.md) supersedes the original roadmap. The workspace reset, financial example and model boundary remain in effect.

## Context and decision

The requested product now starts with financial rules. Retire the old verifier in full and begin with the engine, CLI and optional Codex adapter. Keep the intentional-change contract and documentation discipline from 0006 and 0007. This supersedes their compatibility and file layout decisions.

## Alternatives and consequences

Carrying two stacks would spend the first milestone on migration and provider upkeep. A source translator from day one would combine uncertainty about program semantics with solver integration. Start with explicit checked models and keep compiled-source verification as a separate acceptance gate.

The reset breaks previous commands and reports. The [migration note](../milestone-0.md) identifies the historical revision and policy tests. Validate the new workspace in isolation, then use real Z3 proofs and witness replay on synthetic payment rules. Never let agent availability or an agent's assessment authorize a release.
