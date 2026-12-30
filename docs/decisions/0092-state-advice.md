# 0092 · Bind advisor requests to state guarantees

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#4-evidence-and-release-policy)

## Context and decision

The [local strategy checker](0091-state-strategy.md) can enforce initialization and preservation. A model-only suggestion would still lack both generated goals in its prompt. For [state advice](../agents.md#ask-for-advice-on-a-state-transition), give the advisor the expanded specification and select the target from a fresh verification of that same manifest. A replacement must pass every original rule and both generated goals. A case split retains the target assertion. A witness may describe an unreachable state.

Bind session filenames to both raw input identities in addition to the existing model, expanded specification, prompt and query budget. Keep these identities local. Check the v2 envelope with the caller's independent files before replaying both attempts and the suggestion. Preserve the original verification even if the provider fails.

## Compatibility and tradeoffs

The v1 pending request and ordinary advice retain their existing formats and response names. With a system the outer advice and replay reports use v2. The nested strategy retains its own v1 shape. Generated obligations consume part of the existing prompt budget. Reject oversized requests before invoking a direct client. No new provider, dependency, write to the model or change to approval policy.

## Validation

Run the recorded guide and `cargo test --locked -p parallax-cli --test state_advice --test state_strategy --test model_advice_transport --test session --test strategy_audit`. Check a repair of a failed transition and its related business claim, a split, stale responses after raw-only edits, unavailable recordings, unapproved targets and a direct transport double. Keep live responses outside the repository.

A subscription session on the synthetic closed-only fixture proposed a single change to `clear`. Its replacement matched the independently checked safe model. All eleven obligations passed, both original failures were repaired at their recorded inputs and local replay rechecked 44 queries. This exercised the session path. The direct executable was tested with a local double.
