# 0105 · Require one ChatGPT login and a text-only Codex turn

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#agent-workflow)

## Context and decision

The [direct adapter](0029-codex-transport.md) originally accepted a matching ChatGPT status anywhere in either stream and ignored unrecognized item events. In isolated CLI doubles, conflicting authentication lines could pass the login gate and a reported tool invocation could precede an accepted response. Neither simulation used an actual provider.

Require a successful status command and exactly one `Logged in using ChatGPT` line across stdout and stderr. Allow blank lines and the known PATH-alias warning. Reject duplicate, mixed and unknown status messages. Continue to clear inherited API keys and service routing, ignore user configuration and require ChatGPT login during execution.

Use the explicit thread-level `--no-subagents` preference in addition to both multi-agent feature disables. In the tested stable client the original feature is deprecated and the second feature can take precedence over the thread preference. Keep read-only execution and all other defenses. Do not retry without the preference.

Accept a single text turn. Reject duplicate JSON keys, extra threads, events after completion, unknown event or item types and reported tool activity. Accept reasoning items without using their contents. A marked commentary message cannot serve as the final answer. Preserve clients that omit the phase or the initial turn marker. Keep bounded streams, redacted errors and the original deadline. Detecting an unexpected event cannot undo any work already performed by an external client.

## Compatibility and validation

Codex CLI 0.180.0 accepted the explicit options in its help parser. The historical 0.172.0-alpha.2 rejected `--no-subagents` and is no longer a supported direct client. The [existing session path](../agents.md#work-in-an-existing-codex-session) and offline recordings remain unchanged. No prompt, credential or provider logs belong in Git.

Run `cargo test --locked -p parallax-agents` and the CLI transport and session tests. Require refusal before execution for ambiguous authentication. Check command, collaboration, web search and MCP items, invalid phases, duplicate keys, repeated thread markers, a completed reply followed by an error, and commentary followed by a valid final reply. Check the direct login gate in an empty client home. Option syntax and an unsigned probe do not establish successful signed-in execution.
