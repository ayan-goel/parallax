# 0087 · Require complete helper selection for a Rust graph check

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#multiple-call-dependency-discovery)

## Context and decision

Running [caller inspection](0082-rust-call-wiring.md) and [helper checks](0084-rust-helper.md) manually allows a reviewer to miss one helper or inadvertently compare files against different graph versions. The [combined check](../graph-sources.md) takes explicit paths, validates the graph and requires exactly one file per contract ID before reading helper files. Keep those bytes for the entire run. Never derive paths from caller or graph text.

Check the full graph afresh with refinement. Even if the caller differs, preserve independent evidence from every helper. Compare each distinct function once under its formal precondition and list all its sites. Their validated contract and model must be identical. Check the actual precondition at every site separately. Opposite definitive results for the modeled contract across sites and helper checks are an error.

## Tradeoffs and migration

The combined diagnostic spends additional queries on repeated modeled claims. That lets each nested check stand independently. Keep the original reporting formats and add a separate v1 envelope. No cache, additional dependency, automatic module resolution or caller execution. A successful comparison of explicitly supplied files cannot establish the contents of an executable crate. This command has no release authority.

## Validation

Run the guide, `cargo test --locked -p parallax-cli --test graph_sources --test helper --test inspect_calls`, `cargo test --locked -p parallax-cli --bin parallax graph_sources::` and the engine's graph and graph_evidence tests. Check repeated calls, missing, wrong or extra mappings, argument swaps, an incorrect model with a matching function, a one-cent source fault, a weak contract requiring refinement, an exact caller failure, contradictory outcomes, a draft, missing tools and a zero budget.

[Decision 0088](0088-graph-sources-replay.md) adds replay of the entire selection.
