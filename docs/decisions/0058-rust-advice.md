# 0058 · Validate a single proposed Rust comparison edit

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#agent-workflow)

[Decision 0074](0074-focused-advice.md) adds an optional witness filter before requesting an edit.

[Decision 0059](0059-advisor-evidence.md) clarifies evidence retention on provider file errors and pending approvals.

[Decision 0068](0068-rust-advice-replay.md) adds a complete offline audit of the recorded edit and both checks.

The [model advisor](0027-agent-workflow.md) can reprove a changed binding without identifying an equivalent source change. The [restricted Rust guards](0057-rust-guards.md) now have explicit physical comparison sites. Use one such site as the only edit surface. Arbitrary patches would enlarge the executable input boundary. Checking only the failing input would miss regressions elsewhere.

## Decision

Add [advise-rust](../rust-advice.md) as a separate optional diagnostic. Require a fresh complete comparison with a compiled counterexample for the approved required target. Retain all results and require an independently selected provider. Bind existing-session requests to both original functions, spec, timeout and prompt. Use the same structured response checks for a recording, an existing session and opt-in direct ChatGPT access. Omit baseline text from the prompt. The compiled witness still reveals observed values.

Allow one zero-based threshold index and one different allowlisted operator. Resolve the inspected position against the frozen candidate bytes and replace just that token in memory. Keep the baseline, specification and budget fixed. Repeat the complete grammar, solver and compiled checks. Re-evaluate each original violation on both models and batch the old assignments into a new restricted compiler harness. Require the original baseline outputs and agreement between compiled behavior and the interpreter. Reject contradictions with proven claims. Preserve failures even if the selected example now passes.

## Limits and compatibility

The extra comparison and compiler run cost time and depend on a stable toolchain. A diagnostic can show the proposed edit and witness outcomes without establishing the correctness of arbitrary Rust, agent explanations or source provenance. History and release decisions still come from a separate check on the adopted bytes. No writes to the source, implicit live calls, changes to model advice, existing report migration or new dependencies. The role is `rust_advisor`. Diagnostic target `rust_advice` uses version 1.

## Validation

Run the [offline example](../rust-advice.md#try-the-synthetic-fee-regression), `cargo test --locked -p parallax-agents`, `cargo test --locked -p parallax-rust --lib repair::` and `cargo test --locked -p parallax-cli --test rust_advice --test rust_advice_transport`. Cover multiple old failures, wrong and missing operators, altered inputs and budgets, UTF-8 comments, repeated sites, draft and passing targets, a new regression despite a resolved witness, unavailable tools and provider failure. Direct transport tests use a synthetic subprocess double without credentials.
