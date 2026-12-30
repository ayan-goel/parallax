# 0068 · Audit a proposed Rust edit across two source checks

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#agent-workflow)

## Context and decision

Two successful [source audits](0038-source-replay.md) cannot establish that the replacement followed the [suggested edit](0058-rust-advice.md) or resolved the recorded violations. Running a new comparison alone may yield different legitimate counterexamples. Preserve the actual original assignments.

Add `advise-rust --audit FILE` with mandatory `--recorded FILE`. Use the original specification, baseline, candidate, target ID and budget from the invocation. Accept only a complete v1 Rust advice diagnostic. Select the new operator and physical comparison from the separately validated reply and original candidate. Do not use saved offsets or source as instructions. Compare the complete edit description, suggestion, ID, provider vocabulary, diagnostic, authority flag and saved exit. Reject extra and duplicate fields.

Audit both original and replacement comparisons with their own reconstructed queries, source locations, restricted grammar and compiled observations. Require the same frontend and solver settings, an approved required violation for the named target and the same baseline and requirements. Reuse the live repair batch on the validated original observations. Compare every ordered witness, including its original and replacement outputs and resolved flag. A reproduced violation remains a violation. A pending approval remains pending even after successful replay.

## Compatibility and trust

Keep the existing advice output and live workflow. New `rust_advice_replay` v1 includes the supplied report and recording digests, both attempted source audits, number of original violations replayed and the saved exit separate from the audit exit. Nested report digests identify compact reserializations. No provider, stored credentials, writes to source files or new dependencies. No migration. Costs include two full source audits and an extra compiled batch. The provider label is descriptive. The tool cannot authenticate the actual author or prove that a freely replaceable reply was the original one.

## Validation

Run [the example](../rust-advice.md#audit-a-saved-suggestion) and `cargo test --locked -p parallax-cli --test rust_advice_audit --test rust_advice --test rust_advice_transport --test source_evidence`. Require multiple old violations, an edit still failing other inputs, a pending approval, tampered locations and outputs, missing or falsely resolved witnesses, changed suggestions, duplicate keys, invalid document shapes, unavailable tools, timeout mismatch and rejection of live modes.

[Decision 0101](0101-rust-repair-samples.md) adds bidirectional interpretation of saved and fresh samples without changing the compiled batch.
