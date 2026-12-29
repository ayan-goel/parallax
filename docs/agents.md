# Codex review

The only live agent command in v0.1 is `parallax review FILE`. It returns a draft with `findings`, `ambiguities` and `boundary_cases`. A reviewer decides how to interpret the suggestions. An [independent agent](decisions/0018-delegated-review.md) can review and approve new project requirements separately from this command. No generated content is loaded by `verify`.

## Local setup

Install a Codex CLI compatible with the flags in [the adapter](../crates/parallax-agents/src/codex.rs). The development smoke test used `codex-cli 0.180.0-alpha.5.1`. Use `codex login` to sign in through ChatGPT if needed. Check `codex login status` for `Logged in using ChatGPT`.

```sh
cargo run --locked --bin parallax -- review examples/fees/rule.txt
```

This is a live remote request and can consume subscription allowance. Use only text authorized for the provider. The adapter lets Codex manage its own login, checks for the ChatGPT status, forces ChatGPT authentication, clears inherited API keys and ignores user configuration for execution. Incompatible flags, expired login, usage limits and provider failures stop review with exit 3. There is no automatic retry or alternative payment path.

Each invocation uses an ephemeral, read-only session in a temporary directory. Parallax sends the prompt and supplied UTF-8 text over stdin. It disables shell tools, apps, plugins, browsing, search, memories and nested agents. It accepts at most 16 KiB of input and 64 KiB of response under a 120-second deadline. Schema checks reject extra fields and empty reviews. These controls limit access and output shape. Review accuracy and service-side retention remain outside the verifier's guarantees.

## Specification review and future drafting

Use `review-spec` to compare a proposed manifest against an independently trusted revision. Codex provides advisory text only. Automated typed drafting remains future work. Start with [the synthetic rule](../examples/fees/rule.txt). A drafting agent should propose typed requirements and contrasting examples, citing each source passage. A separate critic should challenge threshold equality, units, missing membership checks, rounding and overflow. Both outputs remain drafts. An explicit review must identify any changes to domain, guard, assertion or approval before verification.

Keep open business questions visible. For example, this model receives prior settled volume as an input. Defining its calendar, time zone and treatment of reversals belongs to a separate upstream rule. A proof about the fee cannot establish that those inputs were computed correctly.
