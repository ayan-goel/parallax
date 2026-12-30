# 0036 · Drive Parallax from an existing Codex session

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#agent-workflow)

[Decision 0059](0059-advisor-evidence.md) clarifies evidence retention on provider file errors and pending approvals.

[Decision 0061](0061-draft-comparison.md) compares raw proposals separately from ID retention.

[Decision 0062](0062-draft-revision.md) adds explicit interface retention with the original context.

A cloud agent can use the CLI even when a managed proxy blocks a second Codex process. Existing recordings can also be accidentally paired with another task. Add an explicit [session workflow](../agents.md#work-in-an-existing-codex-session) for draft and advice. Keep the original recording and direct provider options unchanged. Avoid implicit fallback because it would obscure the origin of responses and potentially charge for an unexpected request.

Emit a JSON request on stdout when a response is absent. Use the existing incomplete exit code 2. Keep the directory private and trusted. Parallax reads regular files and writes none. Derive the filename from SHA-256 over the literal prefix `parallax-session-v1` followed by the role, prompt and each input, each prefixed by its byte length as an unsigned big-endian u64. Include the exact context and optional prior proposal bytes, plus the raw author response for critique. Advice binds the exact spec and model, the eight-byte big-endian query budget and a prompt containing the target, outcome and witness. Rerun the original check before consuming advice. Changes can require a fresh task even for equivalent inputs. Do not trust filenames as evidence of identity, authorship or independence.

A previous draft supplies a distinct nonempty ID set only. Require every retained ID in the locally validated proposal. Allow additions and review changes separately. The CLI cannot infer whether a reused name still means the same thing. Reviewers should consult the original intent and assumptions. A critic receives a validated proposal. Agent JSON always remains advisory.

Keep the [transport contract](0029-codex-transport.md) for direct sessions. Reject repeated turn starts, and distinguish the nonfatal PATH alias warning from a fatal runtime initialization error. No new runtime dependencies or migration. Validate with `cargo test --locked -p parallax-agents` and `cargo test --locked -p parallax-cli --test session` including stale context, edited drafts, dropped IDs, changed models and conflicting provider flags.
