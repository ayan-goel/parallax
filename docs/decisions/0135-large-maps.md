# 0135 · Let a large public repository open at a pinned revision

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

One of the five final projects exceeded the archive budget. Increasing the maximum compressed or expanded download would make all public requests more expensive. Instead use GitHub's public tree and a bounded set of raw source files. This is a second route to the same map.

## Interface and trust

Only a known archive capacity exception enables this path. A private or mismatched repository, bad archive identity, invalid structure, redirect or transport error is not a size signal. Never send credentials for an anonymous map. Require GitHub's canonical repository identity and public status, then pin the commit. A file picked within that snapshot retains its revision. A refresh may advance it.

Read at most eight MB of public metadata per request. Use only listed regular blobs, up to 240 KB each, with at most 24 distinct reads per map request. Keep the initial six-file budget and disclose partial or truncated trees. Selection by path is less informed when the complete source archive is unavailable. A user can select another file for deeper inspection. GitHub quotas still matter. No source retrieval takes place inside the execution guest.

Test, example and tooling labels use path heuristics only. Rank results for readability without removing a body or changing a denominator. If multiple operations match a question, list the paths and let the reader choose. Never transfer an answer or approval across paths.

## Compatibility and checks

Original map snapshots remain readable. Rebuild to use the new route. Existing evidence, rule exports and Rust CLI contracts do not change. Exercise an oversized checkout, an invalid archive, identity changes, symlinks, duplicate names and a negative GitHub access case with in-process fixtures. See the separate [connection check](../../benchmarks/rulebook/maps/README.md) for the two anonymous trials. No production installation is implied.

A second trial exposed metadata larger than the limit. Read a nonrecursive root, then up to four more source trees by object ID, retaining the same per-response cap and showing an explicit partial-tree warning. Prefer directory and filename tokens such as utils and price over accidental substrings in tooling names. Never silently apply that change of selection to the frozen archive cohort. Material UI and Storybook exercise the new route. No estimate of total coverage follows from the subset.

In reviews, keep every result and count but fold long lists by likely file purpose. For plain returned records, show the union of actually changed fields with one labeled transition. Never imply a particular change happened for the entire input group. Empty sampled differences say no differences observed. Validate against an actual public review and tests of grouped coverage, ambiguity and record changes.
