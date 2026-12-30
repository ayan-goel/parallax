# 0027 · Check structured agent proposals

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#agent-workflow)

[Decision 0070](0070-strategy-replay.md) adds a separate offline audit of splits, repairs and checked model suggestions.

[Decision 0059](0059-advisor-evidence.md) clarifies evidence retention on provider file errors and pending approvals.

[Decision 0058](0058-rust-advice.md) adds a separate advisor for restricted Rust comparison edits.

Extend [prose review](0010-cli-and-review.md) with [inspectable stages](../agents.md). An automatic editing loop could change the question being verified. Keep each stage optional, explicit and reproducible with synthetic recordings. The agent crate now consumes the existing engine and workspace SHA-256 dependencies. Verification still has no agent dependency. Existing CLI defaults and report formats are unchanged.

Use the restricted frontend for source facts. A provider supplies formal draft JSON and another session challenges it. A string envelope accommodates recursive expressions without making a second, provider-specific IR. Decode into strict local types, require nonempty cited passages and exercise both outcomes of each active claim against hypothetical observations. This rejects vacuous examples and copied approval but cannot prove that the intended rule was captured. Keep unresolved objections with the proposal.

For advice, retain the fresh original report inside an immutable baseline. [Proof checks](../strategy.md) generate separate unapproved coverage and case obligations. Treat textual lemmas only as suggestions. Check a repair by changing exactly one model binding and solving all original claims again. Preserve failures outside the target. No file mutation, source repair, automatic weakening or promotion of a draft. This costs extra queries but makes the scope of each result explicit.

The cloud CLI rejected newer convenience flags. Use the compatible web search setting and explicit feature disables for both generations of nested agents and memory. Keep ChatGPT authentication mandatory. Test isolated sessions, malformed output, non-ChatGPT login, provider limits and a failing author with subprocess doubles. Run `cargo test --locked -p parallax-agents`, the [CLI scenarios](../../crates/parallax-cli/tests/agents.rs), the inspection tests and the [strategy regressions](../strategy.md#regression-checks). Keep live access outside CI.

[Decision 0105](0105-subscription-events.md) supersedes the earlier direct-client flag choice. Keep both feature disables and additionally require the explicit thread preference.
