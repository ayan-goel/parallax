# 0010 · Separate model decisions, concrete evaluation and Codex drafts

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#2-current-implementation)

## Context and decision

A reviewer needs to verify, reproduce a single input, or ask about prose. Keep these actions in separate commands with distinct success criteria. `verify` renders one engine report in text or JSON. `evaluate` accepts the same model files and a JSON input map using strings for lossless large integers. Neither command starts an agent. `review` uses an explicitly selected file with the local ChatGPT-authenticated Codex CLI. `doctor` tests the solver independently.

Use a 1 MiB limit per model or specification file to bound local reads of the small v1 format. Reject oversized inputs before parsing. Default each solver query to five seconds to make the interactive example responsive. Include a separate five-second dependency probe and retain the outcomes of later checks after an inconclusive query. The total time can exceed a single query budget.

## Alternatives and consequences

An automatic agent in the proof loop would couple local checks to network availability, spending and model output. An API-key fallback could change billing without the user's knowledge. Keeping drafts advisory requires independent review and leaves CI reproducible. [Delegated review](0018-delegated-review.md) and [structured proposals](0027-agent-workflow.md) extend this workflow. The command-line adapter depends on a compatible Codex executable and login status format. Document the tested version and fail closed.

## Migration and validation

Adds `verify` and `evaluate` alongside milestone 0 commands. [Decision 0015](0015-restricted-rust.md) later introduced source comparison. [Command tests](../../crates/parallax-cli/tests/commands.rs) exercise all four decision codes, unsupported work, exact solver query replay, false witnesses and offline evaluation. [Adapter tests](../../crates/parallax-agents/src/tests.rs) use subprocess doubles for credential selection, schema enforcement and failures. Run a live review only with explicit authorization.
