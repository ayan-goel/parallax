# 0130 · Check the rulebook before an agent finishes

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

A developer can forget to call a standalone preflight, especially when a coding agent completes an edit. Add a local, optional [Codex Stop hook](https://learn.chatgpt.com/docs/hooks) alongside the [ordinary preflight](../../app/README.md#agent-preflight). Keep the checker usable independently by other agents.

## Decisions and tradeoffs

Generate an opt-in POSIX command for an explicit repository, external rules file and fixed base commit. Require the interpreter, checker and export to live outside the checkout under test. These are trusted operator inputs. Physical separation is a check on path selection, not protection against an agent with write access elsewhere. Keep operator configuration and execution permissions separate. No changes to the user's installed hooks or account.

Run only for Stop events with a working directory inside the selected root. Run the same local checker, without advisory access. Limit input to one MiB and child execution to 35 seconds inside a 45 second handler. A saved rule violation, unclassified change, coverage gap or failed run requests one additional pass. At the next Stop, recheck and show the result. No repeated continuation. Never insert untrusted diagnostics, examples, filenames or user prose into continuation prompts. No read access to session transcripts is needed. A hook failure, interruption or bypass cannot authorize a release.

This adds an interface without changing exports or existing Rust tools. Regenerate the configuration for a new baseline and refresh the unsigned export after decisions. The product never installs configuration for the user. The handler itself makes no remote calls. A continuation can use the agent's ordinary model allowance.

## Validation

Run `node --test test/hook.test.ts` from app/. Create an isolated synthetic checkout with spaces and a quote in the path. Exercise the generated shell command with documented JSON on stdin, a passing baseline, a real local regression, a second pass, a new behavior, invalid policy and an unrelated directory. Reject an in-tree policy. This covers the protocol and real checker. Trust prompts and lifecycle wiring in a live Codex client remain separate.
