# 0062 · Preserve the observation interface during a draft revision

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#agent-workflow)

## Context and decision

A proposal can keep the two requested fee IDs while replacing a comparison of old and new fees with a single fee schedule. Both are well-typed. [Draft comparison](0061-draft-comparison.md) must leave those incompatible observations unresolved. The [original session mode](0036-agent-session.md) intentionally provides only prior IDs.

Add `draft --session DIR --revise PROPOSAL --previous-context FILE`. Validate the prior raw proposal, including all citations and examples, against its own context. Give the author the new context and the prior sorted IDs, exact scope string and ordered typed input and output lists. Treat these prior values as untrusted data. Withhold the previous document, annotations and reference expressions to reduce anchoring. Reject missing IDs or any change to that interface after ordinary validation and before requesting critique. Keep additions and formal changes visible for separate review. The critic receives the new context and validated draft.

Both filenames use the existing framed session digest with exact new context, prior proposal and prior context bytes, in that order. Critique also binds the raw new proposal. Even an uncited change to the prior context invalidates both tasks. The names do not authenticate authorship.

## Alternatives and compatibility

Keeping only IDs allows incompatible observations. Requiring this interface in every session would block intentional schema changes and require unavailable prior contexts. Keep the new choice explicit, incompatible with recordings, direct requests and ID-only retention. Existing tasks, v1 draft output, limits and dependencies stay unchanged. No migration. A new context may invalidate the earlier scope. An independent reviewer must check that assumption even with an unchanged interface.

## Validation

Run the [revision example](../agents.md#revise-a-draft-with-the-same-interface) and `cargo test --locked -p parallax-cli --test revise --test session --test draft_comparison --test agents`. Exercise incompatible modes, invalid prior citations, private old text, UTF-8 errors, changed scope, renamed outputs, reordered fields, dropped IDs, changed descriptions and task separation for both roles.
