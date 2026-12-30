# 0017 · State invariants and concrete histories

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#5-roadmap)

[Decision 0056](0056-state-replay.md) adds replay for this proof format.

## Decision

Separate preservation of an invariant from reachability of a particular failure. Checking many short histories can find mistakes but cannot establish preservation for arbitrary sequences. A proof obligation about all states may include unreachable states. Provide both views while retaining the existing v1 model and manifest.

[System v1](../../examples/refunds/system.json) has a positive revision, approval flag, nonempty lists of state and event input names, and one Boolean invariant. Unlisted input fields are fixed parameters. State and events are disjoint. Each state field `x` must have corresponding same-type outputs `initial_x` and `next_x`. Restrict the invariant to state and fixed inputs. References to transient events, outputs and implicit helpers could give initialization and preservation different meanings.

## Induction

`induct` retains every original requirement, then generates two required IDs. The original file must have a required claim. Count both generated claims toward the model limits. Neither ID can already appear in the manifest.

- `IND-BASE` requires every initial field to be defined and the invariant to hold after substituting each initial output for its state variable. Quantify over all input assignments, including arbitrary state and event seeds.
- `IND-STEP` assumes the invariant on the current state. For all event values, require every successor field to be defined and the same invariant to hold on that successor.

A pass establishes the supplied invariant over sequences of modeled atomic events starting from reset. An individual transition claim still has its own stated guard. A failing step refutes the induction obligation without necessarily establishing reachability. The `state_invariant` v1 report includes the original file IDs, system and underlying fresh proof report for the expanded specification. The trust model is reviewed local inputs. The verifier does not infer invariants or certify arbitrary temporal properties.

## Concrete replay

`trace` uses the ordinary checked interpreter to simulate one explicitly finite history from reset. The result has no release authority. The `finite_trace` v1 document accepts a map of constant values and zero to 256 event maps. Use decimal and Boolean strings. Seed state and event fields with zero or false to compute reset. Subsequent states come exclusively from the previous successor. Reject duplicate or missing fields, state overrides and invalid values even in later events. Bound retained observations to 32,768 cells (event count times total inputs, outputs and requirements). Each file is limited to 1 MiB.

Trace reports observations per event, invariant values, required violations, undefined guards and a possible stop reason. A completed trace exits 0 even if it demonstrates a violation. Invalid inputs or an undefined successor return 2. Execution failures return 3. Use `--format json` for the structured record. The [refund example](../../examples/refunds/README.md) separates conservation from at-most-once crediting. It exercises an accepted first request, a duplicate, invalid amounts and maximum balances. Serial delivery, durable state and the modeled effects are assumptions. A real settlement service must separately justify these assumptions.

## Validation and migration

Run [system tests](../../crates/parallax-engine/tests/system.rs) and [refund tests](../../crates/parallax-engine/tests/refunds.rs). Break reset and the transition independently, change the admitted domain and remove approval. The faulty model preserves the monetary invariant while violating duplicate suppression. Existing commands and evidence formats remain compatible.
