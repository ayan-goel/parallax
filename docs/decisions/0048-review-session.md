# 0048 · Review a rule in the current agent session

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#agent-workflow)

## Decision

Allow the [existing session workflow](0036-agent-session.md) to review a single prose rule. A second signed-in Codex client may be unavailable on a cloud worker. An explicit choice keeps provider use visible and avoids sending data elsewhere when a session file is absent or malformed. The [direct review command](0010-cli-and-review.md) keeps its original output, ChatGPT login and transport requirements. No migration or new dependency is required.

Run from the repository root with the release binary on PATH.

```sh
work=$(mktemp -d)
parallax review examples/fees/rule.txt --session "$work"
```

On a missing reply, print a v1 `agent_request` for role `reviewer` with status `awaiting_response` and exit 2. Its prompt contains the selected rule. Keep this output private. Bind the filename to the role, shared review prompt with the required schema, and exact UTF-8 rule bytes. Save just the response object to the requested basename in the trusted directory and repeat the command. The CLI never starts a provider in this mode.

The response must contain exactly three arrays of nonblank strings named `findings`, `ambiguities` and `boundary_cases`. Require at least one suggestion across the arrays. Let only the local validator attach status `draft`. On success, print a v1 `rule_review` diagnostic with those arrays, status, `rule_sha256`, provider `session`, `release_authority: false` and exit code 0. A caller can move a reply between filenames. This check detects accidental mismatches and cannot authenticate an author, establish the correctness of the rule or approve it.

## Validation

Limit rules to 16 KiB and replies to regular files of at most 64 KiB. Empty rules and malformed suggestions exit 2 without a new request. File and size failures exit 3. Keep response contents out of diagnostics on failure. Test [stale inputs, unknown fields, private errors, size limits and a mock provider](../../crates/parallax-cli/tests/review_session.rs) with `cargo test --locked -p parallax-cli --test review_session`. Run `cargo test --locked -p parallax-agents` for the shared validator and direct adapter.
