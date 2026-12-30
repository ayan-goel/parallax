# 0043 · Preserve compiled observations across source revisions

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#model-evidence-replay)

[Decision 0066](0066-state-history.md) adds v3 snapshots for complete induction proofs.

## Decision

Extend the [local archive](0034-history.md) to retain a plain [restricted Rust comparison](0038-source-replay.md) together with the two original source files. Saving the translated model alone would lose the compiler identity, executable observations and evidence connecting a claim to a specific source pair.

Use `history archive --base FILE --candidate FILE` in place of `--model FILE`. Rebuild and audit the full wrapper before publication. Use `history replay --include-source` to allow the same compiler and restricted harness checks on replay. Selecting a directory for ordinary model diagnostics must never implicitly execute archived source. A source entry encountered without that flag is a gap. Source and model entries share a single no-clobber namespace so replacing evidence by changing its kind is impossible through these commands.

## Compatibility and comparison

Preserve v1 model snapshots and their checksum. Version 2 snapshots contain `version`, `revision`, `spec`, `base`, `candidate`, `report` and `sha256`. Compute SHA-256 over the ASCII prefix `parallax-history-v2`, followed by revision, specification, baseline, candidate and source report as exact UTF-8 strings. Prefix each with its byte length as an eight-byte big-endian integer. Reject unknown fields and mismatched versions. The 16 KiB source limits fit inside the existing archive envelope. Keep the same private storage, atomic publication, ordering and trust assumptions. No migration or new dependency is needed.

The new `source_archive` and `evidence_history` diagnostics use version 1. Preserve default `model_archive` and `model_history` output. Compare adjacent source outcomes only under the same specification, baseline function bytes, frontend version, compiler identity and flags, engine, solver and query budget. Treat transitions between source and model as incomparable. The harness digest can change with the candidate and selected satisfying assignments, so require it to match when replaying each individual report and exclude it from settings comparison. Compare definitive outcomes on identical manifests and generated models across the full sequence to detect contradictions. A successful audit carries no release authority.

## Validation

Run `cargo test --locked -p parallax-cli --test history --test source_history` and the [source walkthrough](../history.md#replay-a-restricted-rust-comparison). Exercise opt-in, model compatibility, mixed labels, changed baseline bytes, regression and repair, invalid snapshots, tampered compiled observations and attempted replacement across formats. The archive cannot authenticate who produced a report, prove Git ancestry or establish that labels are complete.
