# 0066 · Track induction proofs across model revisions

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#model-evidence-replay)

## Context and decision

The [model archive](0034-history.md) stores one calculation and its requirements. Extracting the nested proof from an induction report loses the original invariant and the mapping from state fields to initial and successor observations. A proof against a different invariant cannot establish that a regression was fixed.

Add [state snapshots](../history.md#replay-an-induction-history) under the same no-clobber labels as models and [Rust pairs](0043-source-history.md). Use the [state auditor](0056-state-replay.md) before publication and on replay. Require `--include-state` to select the new target in history replay. This keeps ordinary model timelines unchanged. The flag does not enable Rust compilation.

Keep original and expanded specification digests separate. Use the expanded digest and model digest for identical-obligation contradictions. Compare adjacent state revisions only under identical original specification bytes, system bytes and settings. Classify target changes first, then system changes, then ordinary requirement and settings changes. Even whitespace in the system document interrupts comparison. This conservative choice avoids guessing which invariant changes are harmless. Keep all generated and ordinary claims in order. A step counterexample need not be reachable.

## Storage and compatibility

Snapshot v3 uses the literal ASCII domain `parallax-history-v3` followed by the exact UTF-8 revision, specification, model, system and complete induction report, each preceded by an eight-byte big-endian length. Use lowercase SHA-256 hex as in v1 and v2. Limit the envelope to 38 MiB plus 1 KiB for escaped JSON and metadata. Enforce the old 36 MiB plus 1 KiB envelope limit after identifying older formats. The report and individual inputs retain the existing state replay limits. A private trusted directory remains necessary. An archive checksum does not authenticate the writer.

New `state_archive` v1 receipt. Replay uses `evidence_history` v1 when either optional target is requested. Older clients cannot read the new snapshots. No migration, verifier semantics or dependency changes.

## Validation

Run the guide and `cargo test --locked -p parallax-cli --test state_history --test induction_replay --test history --test source_history`. Check a known duplicate payment, a fix, changed system and manifest bytes, ordinary model transitions, substituted systems with recomputed checksums, missing opt-in, timeout mismatch, conflicting input modes and publication without replacement.

[Decision 0095](0095-state-cache.md) also permits v2 induction reports inside v3 state snapshots.
