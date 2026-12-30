# 0013 · Bind approval to a reviewed specification

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#approval)

[Decision 0081](0081-policy-replay.md) adds an audit of saved policy comparisons and symbolic witnesses.

[Decision 0072](0072-git-policy.md) supports separate policy review between committed manifests.

A proposed file can copy its predecessor's approval flag, remove a required ID or change a definition indirectly. Require a separate trusted manifest for revision-aware checks. The caller must supply that baseline from a protected revision. This is an explicit trust boundary. No code in the proposal can establish that the supplied baseline is trustworthy.

`review-spec` compares requirements by ID, including transitive reference definitions, revision, scope, interface, description, required status and approval. Manifest order alone carries no approval meaning. Changed, added, deleted and draft entries require review, including advisory edits. An empty required set cannot pass. Reject malformed manifests before invoking a solver.

Use shared input variables and arbitrary shared observations with explicit validity bits. Check guard definedness, lost coverage and weakened assertions separately. Replay each candidate witness through both interpreters. Outputs here describe a possible observation under the contracts. They need not be produced by a particular calculation. An incompatible interface, changed scope, timeout or unconfirmed assignment leaves review unresolved. Even an equivalent rewrite requires approval.

`verify --baseline-spec` applies this check to the same proposal bytes before running the model. This avoids a second read and prevents a favorable result on a changed requirement from authorizing release. Standalone `verify` preserves the v1 convention for an already trusted manifest. Automatically treating the current file as a baseline would defeat the purpose. See the [reproduction and acceptance checks](../incremental-verification.md#2-review-the-requirements-themselves). Existing evidence needs no migration.

[Decision 0028](0028-approval-records.md) adds a separate, optional check of the exact reviewed model and manifest.
