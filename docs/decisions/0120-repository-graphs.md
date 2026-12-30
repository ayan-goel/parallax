# 0120 · Include reviewed call graphs in repository checks

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and choice

At commit `fed2ebf`, the [starter](0119-init-check.md) accepted 25 of 30 example Rust files when given the separate trait for its three implementations. Three remaining files are a caller and two functions already covered by the [graph source checker](0087-graph-sources.md). The other two are the standalone trait declaration and a deliberate rejection case. No standalone draft was produced for any of the 147 Rust files under the crate source directories, which include tests. This is a file-level measure of the starter's limited input shapes, not an estimate of repository correctness.

Reuse [the existing graph selection and replay](../graph-sources.md) as another type of [repository check](0118-repository-checks.md). The owner supplies explicit contract IDs, caller, helper paths and a protected graph. Require an exact mapping and preserve all graph stages, caller inspection, helper observations, disagreements and scope limits. The caller remains unexecuted. The tool cannot infer a project's graph by scanning filenames.

## Compatibility and tradeoffs

Use repository_check v2 for lists containing a graph and retain v1 otherwise. Omit the new helpers field on older entries. Bind changed helper paths to the inventory and flag graph edits for separate review. Require a positive match on the same source or helper path for each changed Rust file. Graph entries cannot infer a rename or cover a deletion. Keep invalid or incomplete nested comparisons outside successful aggregate replay. No change to the direct graph command, dependency list, solver budget or authority.

## Validation

Run [the guide](../repository.md#include-a-caller-with-several-helpers), `cargo test --locked -p parallax-cli --test revisions --test graph_sources`, and replay a v1 repository report from before this change. Exercise a modified protected graph, omitted and deleted helpers, ambiguous selections, a one-cent cap regression and a mixed configuration. Require the same original model decision on a changed concrete helper, a separate native refutation and replay of all four helper records.
