# Financial verification architecture

| Package | Responsibility |
| --- | --- |
| [vergil-engine](../crates/vergil-engine/) | Pure release policy and the typed model, concrete interpreter and Z3 adapter. |
| [vergil-cli](../crates/vergil-cli/) | Local entry point. Commands own file access, presentation and process exit codes. |
| [vergil-agents](../crates/vergil-agents/) | Optional Codex integration. Model outputs have no release authority. |

The engine has no dependency on the agent crate. Every decision starts with a complete manifest. Match evidence by exact ID, revision, encoding and assumptions. Keep advisory checks visible. Incomplete work and execution failures remain distinct.

## Model verification path

1. [IR](../crates/vergil-engine/src/ir.rs) parses the manifest and calculation. [Compilation](../crates/vergil-engine/src/compile.rs) resolves names, checks types and isolates the reference rules from the candidate.
2. [Encoding](../crates/vergil-engine/src/smt.rs) emits a shared SMT-LIB prefix. [Verification](../crates/vergil-engine/src/verify.rs) adds feasibility and violation predicates for each ID.
3. The [Z3 adapter](../crates/vergil-engine/src/solver.rs) handles one query per process. The [interpreter](../crates/vergil-engine/src/eval.rs) rechecks assignments without SMT.
4. [Policy](../crates/vergil-engine/src/policy.rs) derives the exit code from all outcomes. The CLI renders the same report as text or JSON.

## Agent boundaries

Code understanding identifies the relevant definitions. A specification agent proposes formal claims, then a separate critic challenges assumptions and boundaries. A human reviews the resulting contract. A proof agent can propose lemmas or decompositions, provided the engine checks their implication and discharges all subgoals. A diagnosis agent can suggest repairs and request another run against the unchanged approved specification.

These are roles in a staged design. The first integration is one explicit, read-only review of user-selected text. The verification loop must remain reproducible offline. A model proof says nothing about a production implementation until a frontend establishes correspondence.
