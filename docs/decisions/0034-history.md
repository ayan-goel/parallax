# 0034 · Preserve and replay revision-labeled model evidence

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#model-evidence-replay)

[Decision 0066](0066-state-history.md) adds v3 snapshots for complete induction proofs.

## Decision

A cache can evict a proof, skip a failed obligation and change after a fresh check. Keep a separate [append-only archive](../history.md) of explicit revision labels, exact input bytes and complete standalone model reports. Use the [existing evidence audit](0025-evidence-replay.md) both before publication and on every replay. Reconstruct all queries and rerun them locally, including every reused v2 proof. Neither command changes the original evidence formats or release policy.

The caller chooses the expected query budget independently of the snapshot. Process at most 32 distinct labels per replay in the supplied order to limit retained summaries and repeated solver work. Do not infer ancestry or use wall-clock order. An audit-confirmed historical violation remains a violation. Reject unsupported formats and unresolved attempts at publication. For an unarchivable run, the caller should list that revision during replay to record the gap. Missing, corrupted, policy-incomplete or unconfirmed evidence interrupts comparison. A gap always remains visible and cannot become a fix.

Compare adjacent complete reports only under identical manifest bytes and run settings. Changes to either are separate events. Count approved required refutations by stable ID, preserve all claim summaries and flag contradictory definitive answers for identical model and specification bytes as execution errors. Cached hit counts and solver timings are observations. They do not determine whether two sets of requirements are comparable.

## Storage and trust

Use a single JSON object containing `version` 1, `revision`, `spec`, `model`, `report` and `sha256`. The three document fields contain original UTF-8 text. Compute SHA-256 over the ASCII domain `parallax-history-v1` and the revision, spec, model and report in that order, each prefixed with its eight-byte big-endian byte length. Validate the embedded label, checksum, type and size before evidence replay. The archive envelope has room for twice the combined input limits plus 1 KiB, since quoting valid JSON text can double its length. Formatting the outer JSON differently preserves the same snapshot identity.

Publishing several independent files would expose torn snapshots. Instead stage one private temporary file in the destination directory, sync it and publish with no replacement. A crash can leave an unreferenced staging file. Only a final revision filename is eligible for replay. On Unix, check ownership and permissions, reject symlinks at the root and entry, open entries without following links and sync the directory after publication. If the final sync fails, inspect the revision before retrying. Trust the local filesystem, ancestors and account. Other platforms lack these Unix ownership and directory sync guarantees.

The CLI uses existing workspace dependencies Serde and SHA-256, promotes tempfile to a runtime dependency and uses rustix on Unix. No external service or new verifier backend is involved. Archive contents include complete evidence and may be sensitive. Keep trusted receipts independently. The archive does not authenticate authorship, the origin of a Git revision or the completeness of the supplied history. An authorized filesystem writer can replace all data and recompute a matching checksum. No migration of existing reports or caches is required.

## Validation

Run `cargo test --locked -p parallax-cli --test history`. The [integration tests](../../crates/parallax-cli/tests/history.rs) reproduce a regression and a fix after deleting the originals, replay reused v2 proofs without the cache, separate changed settings and requirements, reject an inconclusive attempt, and preserve gaps. They cover competing publication, duplicate labels, traversal attempts, unsupported versions, missing, truncated, renamed and edited snapshots, an unavailable solver and Unix symlinks. The [fee example](../history.md#replay-a-regression-and-a-fix) reproduces the threshold failure on the public CLI.

[Decision 0043](0043-source-history.md) adds a separate source snapshot version and explicit opt-in for compiled replay. The model format remains unchanged.
