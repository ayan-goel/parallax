# 0032 · Validate dependency predictions against fresh graph checks

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#multiple-call-dependency-discovery)

The existing [contract graph](0023-call-graphs.md) records a site’s transitive dependencies. A changed helper can affect both branches of a diamond. Comparing only contract identifiers misses a changed implementation. Considering every site affected obscures disconnected work.

Infer direct producer-to-consumer edges from typed, ordered call arguments in the selected graph files. Compare the complete normalized call, including its contract, wiring and implementation. Treat new sites and changes to caller scope or inputs conservatively. Expand to all downstream consumers in the candidate. Keep deleted calls and edge changes visible. A caller may observe every postcondition jointly, so always recheck it under the normal prerequisite rules.

[Discovery](../../examples/graph/README.md#discover-affected-calls) is diagnostic only. Predict an unchanged site only after both original prerequisites pass. Verify both full graphs without proof reuse, with concrete refinement when needed. Check claim identities, revisions, outcomes, versions and budgets for each prediction. Treat a fresh prerequisite failure on a predicted unchanged site as an investigation. An invalid graph cannot yield a partial plan. Report the gap, check the valid side and require a full check after correction. Mismatched manual labels also prevent selection. The verifier still performs all work on valid graphs. No speedup or repository-wide coverage is claimed.

No new dependencies or changes to existing graph reports. Run `cargo test --locked -p parallax-cli --test discover`. Check a labeled diamond, an upstream fault reaching a chain and both branches, a disconnected site, removal, reordered inputs, an invalid edge, unexpected labels and a caller-only regression.
