# 0118 · Run a protected list of Rust checks per repository

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and choice

One [Git comparison](0030-git-revisions.md) leaves scope selection and aggregation to every caller. Adopt a base-owned [repository check list](../repository.md). Resolve the commits before reading the configuration and retain the exact source, requirement and trait identities in each comparison. Always check every entry. A changed-file filter alone would miss a required edit left unimplemented.

Inspect the literal NUL-separated Git tree changes with rename heuristics disabled. Require review for a modified protected file or an uncovered Rust path. Report unresolved entries and keep other results. Prioritize execution errors, then definite regressions, then incomplete coverage. An exact path match does not establish dependency closure. The command makes no claim about arbitrary projects or other file extensions.

## Evidence, compatibility and limits

Use separate v1 repository check and replay documents. Before nested replay, reconstruct both revisions, the configuration, changed paths, check order, query budget and aggregate status. Use the existing Git and source auditors for each conclusive result, including verification of compiled values. Preserve the saved exit separately from audit success. The JSON encoder escapes runner delimiters. Existing single-check formats and commands stay unchanged.

Bound serial execution to 16 entries, Git change data to 1 MiB and complete evidence to 16 MiB. This keeps replay compatible with the existing strict JSON parser. Do not truncate to a passing subset. This initial scope favors explicit coverage over automatic selection and does not add parallel solver load, evidence reuse, dependencies or a hosted service.

## Validation

Run the [guide](../repository.md), `cargo test --locked -p parallax-cli --bin parallax repository::` and `cargo test --locked -p parallax-cli --test revisions`. Use disposable consumer repositories with passing and failing policies, an edited configuration, renamed and missing sources, a new file, a dirty checkout and an unavailable Git executable. Reject reordered, omitted or edited evidence. Verify that a retained old path cannot hide a change during a rename.
