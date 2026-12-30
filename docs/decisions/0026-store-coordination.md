# 0026 · Coordinate local proof storage

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#local-proof-store-coordination)

[Decision 0069](0069-cross-claim.md) checks assignments against all proofs within one model report.

Removing a conflicting entry leaves a gap. A worker that started earlier can publish the same key again after removal. Extend [local reuse](0014-local-reuse.md) with durable quarantine. Preserve the v1 envelope and key algorithm. Upgrade all cooperating processes together. Older clients do not honor the markers.

## Coordination

On Unix take an exclusive advisory lock on the private directory inode during each read, publish, eviction or quarantine operation. A lock on an entry would change identity on replacement. The directory lock uses the existing rustix dependency. Release it before any solver call. Check the marker under the lock even on publication after a cold miss. Use a dedicated trusted local filesystem with directory locks and sync support. Linux subprocess tests exercise this contract. No coordination or eviction guarantee applies on other platforms without this Unix path.

When fresh definitive evidence contradicts an existing validated proof, record the key, requirement, solver and both old and current input digests in a private `<key>.quarantine` file. Sync the marker and directory before removing the old proof. Even an interrupted marker prevents reuse. Report an infrastructure error for the conflict and subsequent attempts with that quarantined key, including forced refreshes. Preserve the original conflict report for investigation. If sealing fails, retire the directory. Do not clear markers to obtain a passing decision.

The guarantee is scoped to operations on that store. A previously returned proof cannot be recalled. [Decision 0046](0046-cold-conflicts.md) extends this protocol to simultaneous cold computations that observe each other at publication. Multiple stores, untrusted writers and uncooperative clients remain outside the trust boundary.

## Capacity and interruption

The store owns private regular files with 64 lowercase hexadecimal characters followed by `.json`, and staging files named `.parallax-stage-` plus twelve alphanumeric characters. Reserve these names for Parallax. Before publication, reclaim abandoned stages and evict oldest proof files first, breaking timestamp ties by filename. Limit committed envelopes to 64 MiB and 4,096 entries. Exclude the replaced entry from incoming capacity accounting, keeping it until atomic rename. Staging can temporarily add one envelope. Markers never count toward eviction and can consume additional space. Other filenames, links and public files remain untouched.

Use [process tests](../../crates/parallax-engine/src/store/process_tests.rs) for stale publication, interruption and restart. [Maintenance tests](../../crates/parallax-engine/src/store/maintenance.rs) cover byte and count limits. [CLI tests](../../crates/parallax-cli/tests/cache.rs) simulate contradictory solver answers. Benchmark [large graphs](../cache-benchmark.md) separately from CI.
