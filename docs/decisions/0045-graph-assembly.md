# 0045 · Assemble graphs using explicit contract identities

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#multiple-call-dependency-discovery)

## Context and decision

The [graph format](0023-call-graphs.md) embeds a complete contract and implementation at every site. A shared dependency can change in a separate file. Resolving by filename makes a rename change meaning. Resolving by contract ID and revision alone permits an interface edit with an unchanged revision to pass unnoticed.

Add [assembly](../assembly.md) as an explicit step before graph checking or [dependency discovery](0032-discovery.md). Accept only module paths supplied on the command line. Require one module per referenced ID, the declared revision and the digest of the full typed contract used by graph v1. The implementation can change under a fixed interface. The expanded graph includes the actual bodies so discovery sees those edits. Reuse the graph validator and deterministic dependency order. Keep both the original file limit and the expanded graph limit. Reject duplicate and unused modules to expose stale or ambiguous selections.

## Scope and compatibility

This adds wiring and module documents at version 1. Existing files, graph evidence, proof keys and release policy remain unchanged. No migration or new dependency is required. Separate assembly costs another serialization and loses file provenance in the generated graph. Keep original inputs separately. A caller can replace a digest and its contract together, so the original wiring still needs trusted review. Assembly cannot confer approval or evaluate a verdict. The example preserves the previously reviewed payment claims and implementations.

## Validation

Run `cargo test --locked -p parallax-cli --test assembly` and the [release example](../assembly.md#reproduce-the-split-payment). Require deterministic output across filename and argument changes, exact agreement with all ten fresh claims of the original payment graph, changed impact and blocked callers after a shared implementation fault, and rejection of missing files, stale approvals, duplicate modules, unknown fields, cycles and oversized expansions.
