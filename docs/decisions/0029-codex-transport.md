# 0029 · Preserve managed transport for subscription requests

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#agent-workflow)

A valid ChatGPT login checks local identity. The [original adapter](0027-agent-workflow.md) cleared the managed proxy and certificate settings along with credentials. A live probe using the configured proxy reproduced a denied CONNECT tunnel, followed by Codex reconnect attempts. Increasing the deadline would hide a configuration problem.

Forward only the existing runtime allowlist and HTTP proxy, bypass and certificate settings listed in [the adapter](../../crates/parallax-agents/src/codex.rs). Trust the invoking environment to supply these values. Keep forced ChatGPT login, default provider routing, TLS verification, session isolation and the existing no-tools policy. Never forward an API key or provider URL override. A proxy grant is still needed for the actual destination. A read-only sandbox can separately prevent Codex from initializing its own local state.

Require a CLI with newline-delimited JSON events. Read stdout and stderr concurrently with stdin. Cap each stream at 512 KiB to allow framing and escaped JSON while retaining the 64 KiB message limit. Accept only the last completed agent message in a completed turn after a successful process exit. Stop the subprocess on a proxy 403, terminal error or invalid stream. Report fixed diagnostics without exposing the provider text. The deadline still covers login and execution. Parallax never starts a replacement request automatically.

The local command and recording formats are unchanged. No new dependencies. Run `cargo test --locked -p parallax-agents` for proxy settings, failures during reconnection, malformed events, truncated sessions, output limits, redaction and isolated drafting. The [live procedure](../agents.md#live-subscription-use) requires explicit authorization.

[Decision 0105](0105-subscription-events.md) tightens login and event handling and requires a client supporting explicit subagent opt-out.
