# How to evaluate a change

A release check answers a question about a specific set of requirements. Counting generated proofs cannot tell us which of those requirements were satisfied.

## Build a reproducible corpus

Version each baseline and candidate pair, an independently reviewed manifest, expected outcomes, source provenance, environment and build settings. Include correct changes, equivalent refactors, known violations, ambiguous requirements and unsupported code. Hold out entire projects or rule families. Keep drafting quality separate from proof quality and use customer examples only with explicit permission.

For each task, compare existing tests, property-based testing, historical replay, an agent with normal development tools and appropriate verification tools. Give each the same task, inputs and budget. Report preparation work, exclusions, timeouts and unsupported cases. Separate model-generated drafts from approved rules.

## Report the denominators

| Measure | Definition |
| --- | --- |
| Incorrect approvals | Known violating changes accepted / all known violating changes. Investigate any nonzero count and block that scope. |
| Accounting | Required IDs with an explicit outcome / all required IDs. Materialize absent IDs as not run and report that count separately. |
| Proof coverage | Distinct fully proven required IDs / all required IDs. Separate bounded, unknown, unsupported and skipped work. An empty set is ineligible for success. |
| Specification fidelity | Review agreement, boundary examples and meaningful wrong variants rejected. Track changes to assumptions and domains. |
| Reproducibility | Report confirmed witness replays, reproduced solver answers and independently checked certificates with their own eligible totals. |
| Utility | First useful result, median and p95 wall time, peak memory, cost, review minutes, setup effort and manual interventions. |
| Reuse | Eligible and reused counts, invalidation errors and disagreement with full reruns. |

Record hardware, tool versions, flags, seeds, repetitions and cold or warm state. Compare paired runs. Median describes typical latency with less sensitivity to outliers, while p95 shows slow reviews. Publish sample sizes and avoid extrapolating from small samples. Zero known incorrect approvals in a finite corpus establishes only that observation.

## Repeated revision checks

Run the [milestone 2 sequence](incremental-verification.md) against fresh verification on every revision. Report claims affected, actual backend calls, reuse eligibility and hits, stale decisions, and elapsed time including analysis and storage. Record misses and their reasons. Separate predicted savings from measured work avoided. A mismatch on any definitive result requires investigation before rollout.

For tool comparisons, freeze the same reviewed requirements, input domains, observations, assumptions, revisions, budgets and strict handling of missing results. Record tool versions, supported subsets, trusted translation and evidence strength. Include unit and property tests as a baseline. Compare source verification only when both tools accept the same source pair. A model result belongs in a separate category.
