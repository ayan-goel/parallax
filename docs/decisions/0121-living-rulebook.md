# 0121 · Make reviewed behavior the durable product

**Direction accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

## Context

A baseline can be wrong. A requested change can deliberately break equivalence. A checklist of previously known properties can also miss a surprising new difference. The [continuous verification direction](0011-parallax.md) needs a way for people to see those differences, decide which to allow and keep the decisions through future rewrites.

## Decision

Adopt the [living rulebook](../product.md) as the product specification. Target a hosted GitHub app with a matching preflight for coding agents. Begin with deterministic money logic and expand next to cloud infrastructure. Treat the independently checked difference list, examples, unknowns and human decisions as first-class records. Separate durable intent from the evidence for a particular build.

The hosted product reserves policy activation for an authorized human independent of the proposal author. [Delegated review](0018-delegated-review.md) continues to describe local development and historical example approvals. Neither a local approval flag nor an existing model record automatically establishes hosted authority. Preserve current behavior and evidence formats.

## Alternatives and consequences

A pure equivalence checker would reject the intended discount. A general AI reviewer could describe likely effects without establishing what it missed. A list of regression examples would preserve a handful of inputs without settling the rest of the domain. Requiring a formal policy before the first comparison would put the hardest task first.

Instead, require a real example per observed change and an explicit check of the remaining scope. This increases the cost of confirming coverage. Report partial results when the scope or language prevents closure. The product fails if reviewers must inspect too many cases to trust an answer.

## Migration and validation

This is a documentation-only decision. No hosted data, permissions, agents, checks or policies are created. Future migration requires explicit ownership and fresh review of any imported intent. Existing IDs, histories and evidence remain available under their original assumptions. The [roadmap](../roadmap.md) and [trial protocol](../rulebook-experiment.md) are proposals. Test the core claim on real revisions before committing to the implementation sequence, language expansion or commercial rollout.
