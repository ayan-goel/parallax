# 0023 · Check multiple named calls

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#4b--multiple-unconditional-calls)

[Decision 0065](0065-shared-callees.md) adds a separate opt-in mode for identical implementation proofs within one graph.

[One modeled call](0016-composition.md) cannot express two helpers sharing an upstream result. Add a separate `graph` command to preserve existing files and CLI behavior. Use a single v1 document containing a caller and 1–16 unconditional call sites. The [payment example](../../examples/graph/README.md) gives the complete syntax. The existing 1 MiB file limit and individual model limits apply. No extra service or dependency is needed.

## Boundaries

A call name binds the return value in the caller. Each positional argument names a top-level input or another call with the exact declared type. Reject cycles, duplicate names, unknown references and shadowing. Repetition of a contract ID requires identical typed contracts and implementations. The prefix `__pg_` is reserved for generated symbols. Caller assertions can mention only inputs and outputs. Guards can mention only inputs. Validate helper bodies independently before renaming local bindings so no expression can accidentally capture another call's names.

Process ready sites in lexical order. Record each site's arguments and unique transitive ancestors. Prove every implementation over its own domain, including definedness. Separately inline its ancestors to check that the actual argument values are defined and meet the precondition for every top-level input. Checking these concrete sites costs extra work but avoids confusing an abstract precondition failure with a reachable fault. Check every site even if another fails. Block all caller claims if any prerequisite fails or is unresolved. Preserve execution error, failure and incomplete precedence.

## Why the abstraction covers the concrete caller

For each top-level assignment, deterministic evaluation in dependency order yields one tuple of actual results. The site proofs guarantee the actuals meet every precondition. The implementation proofs then guarantee defined results and true postconditions. Thus this tuple lies in the joint relation. Check the caller over every tuple in that relation, using an independent symbolic input per call.

Arbitrary abstract values may overflow a contract expression even when every actual call is safe. Test preconditions before evaluating postconditions. Require the joint relation to be defined and true. This filter applies only to assumptions after prerequisite proofs. Keep the caller's own guard and assertion checks intact. A guard still needs a feasible sample.

Extra tuples can violate a caller claim. A failed abstract report alone yields incomplete. With `--refine`, verify the original caller against the inlined graph and retain both reports. No retry can bypass a failed prerequisite. Model-level claims do not cover compiled services or conditional calls.

## Evidence and acceptance

The `call_graph` v1 JSON report binds the input bytes, per-site typed contract and implementation digests, both fresh prerequisite reports per site, and any blocked or checked caller claims. Bind the abstract scope to a digest of ordered names, arguments and typed contracts. This conservatively invalidates every joint proof on a contract or wiring change. Implementation-only edits can retain proof keys after all prerequisites pass. Cache use is opt-in.

Run the [engine](../../crates/parallax-engine/tests/graph.rs) and [CLI](../../crates/parallax-cli/tests/graph.rs) tests. Include a broken cap, unbounded actual, cycles, conflicting helper identities, weak contracts with both refinement outcomes, missing approval and timeouts. An independent agent approved CAP, MERCHANT, RESERVE, SUM and PAY-01/02 revision 1 for the synthetic split. Whole cents go to the two shares using floor and ceiling division. The cap keeps both within the addition domain. Approval covers these calculations only.
