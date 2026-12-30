# 0060 · Distinguish invalid model advice requests from Codex failures

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#agent-workflow)

A missing target produced exit 2 in a session and exit 3 with `advise --codex`, although no Codex process started. The CLI classified every error from the direct advisor as a provider failure. Retrying these requests or changing authentication cannot repair the input.

Mark target selection and prompt construction errors with a typed error in the [model advisor](../../crates/parallax-agents/src/advice.rs). Return exit 2 for those failures before login. Keep exit 3 for authentication, transport and unusable direct replies. A malformed caller-supplied recording still exits 2. Preserve the [original attempt](0059-advisor-evidence.md) and the selected provider in each diagnostic. The provider field identifies the requested mode and does not establish that a remote call occurred.

Matching diagnostic strings would couple error handling to the wording of messages. Running the checks a second time in the CLI would duplicate policy. Use the existing validation boundary and keep the public function signature, session prompts, JSON version, limits and dependencies unchanged. Consumers that retried on exit 3 should handle invalid targets and oversized serialized requests as exit 2.

Run `cargo test --locked -p parallax-cli --test model_advice_transport --test session --test agents`. Use a local subprocess double for Codex, real Z3 and the synthetic fee fixtures. Check the original report on invalid targets, an oversized request, a malformed direct reply and a locally verified suggestion. Keep [live subscription tests](../agents.md#live-subscription-use) separate.
