# 0014 · Opt-in local proof reuse

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#evidence-across-model-revisions)

A matching suffix alone cannot identify a query with a shared prefix. A whole-file key discards independent proofs after every edit. Instead, [slice](../../crates/parallax-engine/src/slice.rs) one validated obligation at a time. Preserve all declared inputs in order, then emit reachable nodes in deterministic operand order. The original program remains authoritative for concrete replay. Cross-check the encodings with real Z3, including undefined terms and both branches.

## Identity and authority

The [cache](../../crates/parallax-engine/src/verify/cache.rs) binds checked semantics and encoder versions, engine and solver versions, budget, typed domain and observations, scope, reviewed claim content, named transitive dependencies and complete query bytes. Change the semantics identifier when interpretation or evidence requirements change. Raw file hashes identify the original attempt separately from current files.

Retain only approved proven obligations. Check exact formulas, integrity and the concrete feasibility assignment on retrieval. Always run the full preflight and current release policy. A fresh infeasible guard or satisfying violation contradicts the stored proof. Discard the entry, retain diagnostics and report an infrastructure error. A concrete feasibility sample that already contradicts a proof also prevents success. A zero budget consumes no prior proof.

## Storage and limits

The user vouches for the local directory, ancestors, machine and writing account. Checksums detect damage and cannot authenticate another writer. Do not share the store with untrusted jobs. On Unix, require an owner-only root with mode 0700 and private regular files. Refuse linked roots and leaves. Use atomic temporary-file replacement, a 4 MiB payload limit and an 8 MiB envelope limit. Storage failures trigger fresh work or skip persistence. Investigate any invalidation failure and retire that directory. Concurrent investigations and authenticated cross-machine sharing are outside v1 storage.

## Migration and validation

Uncached runs keep report v1. With `--cache-dir` use [report v2](../model-format.md#report-v2). Existing reports are never imported as cache entries. The local store costs I/O, memory and trust. Keep it optional. Test repeated runs, reversion, edits, malformed entries, tool drift, conflicting evidence and [actual solver calls](../incremental-verification.md#3-reuse-only-validated-evidence).

[Decision 0026](0026-store-coordination.md) extends the store with cross-process locking, quarantine markers and capacity limits.

[Decision 0046](0046-cold-conflicts.md) adds bounded conflict metadata. Only validated proofs qualify for reuse.
