# 0083 · Tie caller inspection to committed module comparisons

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#multiple-call-dependency-discovery)

## Context and decision

[Committed discovery](0063-git-modules.md) verifies the same modeled caller on both sides. An edit to a Rust caller can change which arguments reach each helper without touching any model file. A later working-tree inspection could select different bytes.

Offer [paired inspection](../rust-calls.md#check-both-callers-from-git) through `discover-revisions --caller PATH` and the optional `--candidate-caller PATH`. Reuse the two resolved commit IDs, exact regular blob reader and assembled graphs. Inspect each selected caller against the corresponding graph. Retain graph evidence and both caller results separately. Continue to check all valid module prerequisites. A source mismatch must not change the base wiring or be hidden by agreement on model proofs.

## Limits and validation

Use `git_dependency_discovery` v2 only when the caller path is supplied. Expose the physical identity of each caller and the [structural inspection](0082-rust-call-wiring.md). A skipped or invalid caller requires further checking. Keep the same 16 KiB Rust grammar, 1 MiB Git blob bound, fixed graph limits and existing solver settings. No automatic path discovery, compilation of selected callers, identity authentication or release authority. The user still has to establish that the helper identifiers actually denote the selected implementations. No migrations or new dependencies.

Run the walkthrough and `cargo test --locked -p parallax-cli --test revisions --test inspect_calls --test discover`. Exercise a clean rename, dirty and untracked files, missing base and candidate paths, a changed argument order despite identical passing graph results, a candidate policy edit, invalid CLI selection and unchanged v1 mode.
