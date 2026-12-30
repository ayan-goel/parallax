# 0042 · Audit a graph in dependency order

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#model-evidence-replay)

[Decision 0065](0065-shared-callees.md) adds a separate opt-in mode for identical implementation proofs within one graph.

A decision from an entirely new graph run can match a saved decision that omitted a call, used different wiring or skipped a failed prerequisite. Extend the [single-call diagnostic](0039-composition-replay.md) to [typed graphs](../graph-replay.md). Keep graph v1 and its exact implementation and abstract proof identities. No migration or additional dependency.

Reconstruct the sorted calls and each set of transitive predecessors from the supplied graph. Verify argument order, contract and implementation identities. Use the shared model audit to recheck every nested report with the supplied timeout, including the concrete precondition for each site. Reconstruct the joint abstract contract identity. Require the exact blocked claims on prerequisite failure and permit a concrete attempt only after an abstract refutation with refinement enabled. Derive the final decision from these audited stages. Reject unexpected fields and duplicate keys.

Preserve both attempts on refinement. Keep downstream cache provenance descriptive. Retain the current trust in the model translator, graph lowering and Z3. An aborted diagnostic cannot establish agreement for the unvisited stages. Never execute the report's solver text or use it to choose the graph.

Run `cargo test --locked -p parallax-engine --test graph_evidence` and `cargo test --locked -p parallax-cli --test graph_replay`. Exercise missing or modified sites, dependency order, invalid nested results, cache removal, failed prerequisites, refinement choices, changed bytes and incompatible CLI targets.
