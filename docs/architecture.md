# Parallax architecture

| Package | Responsibility |
| --- | --- |
| [parallax-engine](../crates/parallax-engine/) | Pure release policy and the typed model, concrete interpreter and Z3 adapter. |
| [parallax-rust](../crates/parallax-rust/) | Parse two restricted functions, translate them to a shared model and compare with compiled outputs. |
| [parallax-cli](../crates/parallax-cli/) | Local entry point. Commands own file access, presentation and process exit codes. |
| [parallax-agents](../crates/parallax-agents/) | Optional Codex integration. Model outputs have no release authority. |

The engine has no dependency on the agent crate. Every decision starts with a complete manifest. Match evidence by exact ID, revision, encoding and assumptions. Keep advisory checks visible. Incomplete work and execution failures remain distinct.

## Input and evidence boundaries

- The CLI can authenticate an independent review with a [protected local policy](signed-approvals.md). It checks exact bytes before passing them to the engine. The engine remains independent of signing infrastructure.
- [Git comparison](revisions.md) resolves committed source and uses the policy from the selected base. Replaying an archived report [reconstructs the CI output](git-audit.md) without executing commands found in the report.
- [Graph assembly](assembly.md) resolves explicit modules. [Graph audits](graph-replay.md) reconstruct each concrete predecessor and conditional refinement. [History](history.md) replays standalone model, induction and source results under separate versioned snapshots.
- The [existing agent session](agents.md#work-in-an-existing-codex-session) handles role-specific tasks without starting another provider client. Neither a session response nor a successful evidence audit issues a release decision.
- The [Rust advisor](rust-advice.md) proposes one replacement operator. The CLI resolves a checked position, and the Rust frontend rechecks both files and replays the original counterexamples.

## Model verification path

1. [IR](../crates/parallax-engine/src/ir.rs) parses the manifest and calculation. [Compilation](../crates/parallax-engine/src/compile.rs) resolves names, checks types and isolates the reference rules from the candidate.
2. [Encoding](../crates/parallax-engine/src/smt.rs) emits a shared SMT-LIB prefix. [Verification](../crates/parallax-engine/src/verify.rs) adds feasibility and violation predicates for each ID.
3. The [Z3 adapter](../crates/parallax-engine/src/solver.rs) handles one query per process. The [interpreter](../crates/parallax-engine/src/eval.rs) rechecks assignments without SMT.
4. [Policy](../crates/parallax-engine/src/policy.rs) derives the exit code from all outcomes. The CLI renders the same report as text or JSON.

[Evidence replay](decisions/0025-evidence-replay.md) reconstructs the verification inputs, checks concrete observations and reruns matching queries through the same solver adapter. Its diagnostic cannot change the original decision.

For [state proofs](state-replay.md), regenerate the augmented specification from the original model inputs and system. For [reviewed reports](reviewed-replay.md), reconstruct the approval and baseline checks before auditing the nested proof.

## Repeated verification

The default encoder emits one shared prefix. Every run validates the full model. Without a cache the verifier recomputes all claims. The [impact diagnostic](incremental-verification.md) uses resolved, typed dependencies to explain why evidence would expire. Its predictions have no role in the release decision. The [opt-in cache](decisions/0014-local-reuse.md) uses the same dependency graph and a separate deterministic SMT slice per claim. The full evaluator checks any reused feasibility sample. The default [v1 evidence contract](model-format.md#evidence) is unchanged.

## Checked calls

[Composition](decisions/0016-composition.md) builds separate v1 models for the implementation, its use at a call site and the caller under the approved postcondition. Optional inlining refines an abstract failure without changing the original caller claims. For [call graphs](decisions/0023-call-graphs.md), inline predecessors at each site before using all checked contracts together. Optional [implementation sharing](decisions/0065-shared-callees.md) keeps one passing proof per identical implementation obligation within a run. Each concrete precondition remains independent. These are model-level checks. [Caller inspection](rust-calls.md) checks explicit helper references in source. It does not lower helper calls into executable proof obligations.

## State transitions

The [system adapter](../crates/parallax-engine/src/system.rs) substitutes the initial and successor observations into a reviewed predicate, then checks those generated obligations with the ordinary verifier. A [finite history](../examples/refunds/README.md) uses the interpreter instead. A preserved invariant and a replayed sequence answer different questions. [Bounded search](decisions/0022-bounded-search.md) enumerates histories with the same interpreter and never changes a release decision. [Shared prefixes](decisions/0077-search-prefixes.md) keep only the common steps of the preceding clean word.

## Agent boundaries

Code understanding identifies the relevant definitions. A specification agent proposes formal claims, then a separate critic challenges assumptions and boundaries. A reviewer, including an [independent agent](decisions/0018-delegated-review.md), decides whether to approve the resulting contract. A proof agent can propose lemmas or decompositions, provided the engine checks their implication and discharges all subgoals. A diagnosis agent can suggest repairs and request another run against the unchanged approved specification.

The [managed Codex transport](decisions/0029-codex-transport.md) preserves network settings and rejects incomplete sessions. The [agent workflow](agents.md) supports offline source inspection, recorded or live proposals, separate critique and [deterministic strategy checks](strategy.md). The verification loop must remain reproducible offline. [Source comparison](decisions/0015-restricted-rust.md) adds a trusted translator and compiled observations within a restricted grammar. A general production implementation still needs its own correspondence argument.

Source replay reconstructs a comparison from validated inputs and only returns its compiled observations internally after the full source audit succeeds. The repair checker can then exercise the original counterexamples through the same compiler batch used by a live comparison. No saved report becomes executable configuration or a deserialized live verification.

Strategy policy takes the decision, model identity and ordered claim outcomes through a small internal assessment. Keep the solver queries and witness evidence in their own reports. Repair diagnosis takes the original requirement and its counterexample together, so a newly chosen solver assignment cannot replace the one under review.

Specification review resolves both manifests before preparing the ordered changes and symbolic questions. Only the resulting shared domain and changed claim indices determine the queries. Committed review resolves its two blobs independently of the solver, so review and replay use the same input boundary.

Rust inspections share the existing bounded lexical gate. Each allowed grammar must still consume its entire token stream. Tokenization alone cannot grant access to compiler replay.

The restricted compiler module keeps harness construction and execution private. Each harness decodes its own output shape and uses the same toolchain selection, environment allowlist, timeouts and build identity. Its public caller cannot submit a compiler command.

One restricted helper sample is reconstructed from its typed argument list. The same sample builder and two-claim diagnostic classification are used for live checks and evidence replay, keeping the generated equality separate from approval.

The [model advisor](../crates/parallax-cli/src/agents/model.rs) owns provider selection and the lifetime of the original check. Drafting, advisory replay and standalone local strategy checks remain separate. The advisor cannot replace its baseline with a provider-selected attempt.

The [Git reader](../crates/parallax-cli/src/revisions/git.rs) resolves a revision pair before reading either implementation. A shared ref is resolved once. Specification comparison resolves the baseline separately to preserve its identity even when the proposed revision is unavailable.

The Rust adapter can [prepare an evaluator](decisions/0102-prepared-evaluation.md) once for a fixed translated model. Each concrete input is still validated independently and produces a new full evaluation. Only the immutable program is shared.

[Module translation](module-profiles.md) prepares the exact contract, generated model, source sites and independent observation comparison before selecting a solver action. Keep this input construction separate from execution. Output records still contain the original serialized model and specification for exact replay.
