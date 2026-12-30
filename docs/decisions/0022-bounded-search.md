# 0022 · Find a shortest history from reset

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#5d--bounded-histories)

[Decision 0077](0077-search-prefixes.md) supersedes the choice to recompute every transition of a shared prefix.

A refuted induction step can start in a state no event sequence reaches. [Trace](0017-induction.md) can demonstrate a reachable issue given the right inputs. Add a separate diagnostic to find those inputs within explicit limits. Never alter a proof outcome on the basis of search.

## Enumeration

Use one [alphabet](../../examples/recovery/alphabet.json) in the existing history format. Hold constants fixed. Select events with replacement from the listed assignments. Counts refer to positions, so repeated entries increase the work. Check reset first, then every one-event word, then two-event words and so on in input order. The first observed failure has minimum event count within this domain. Another property or a different input domain could give a different shortest history.

Limit depth to 0–16, alphabet size to 1–16 and total planned histories including reset to 4,096. Reject excessive requests even if reset would fail. The cap bounds repeated compilation and replay. For example, four entries allow depth five (1,365 histories), while six levels would need 5,461. Apply the ordinary trace byte and observation limits to the alphabet and generated histories. Validate the full alphabet through trace before enumeration to reject even malformed later entries. Exclude that validation call from the count.

Use the existing interpreter on one word at a time. This costs repeated compilation but avoids a second implementation of state updates. Enumerating fixed-length words avoids storing an exponential queue. No conjectured state equivalence, solver or external service is required.

## Outcomes

JSON v1 identifies the target as `bounded_search`. Record all four file digests, depth, alphabet size, planned and checked counts, status and diagnostic exit code. The `release_authority` flag is always false.

- `found` (0) records a false invariant at reset or after a step, or a required violation. The nested trace identifies the observation. Reset alone checks the invariant. Ordinary manifest assertions run on events.
- `exhausted` (0) means no such failure in these histories. No universal conclusion follows. History and trace are null.
- `incomplete` (2) stops on an undefined invariant, unresolved required guard or undefined successor. This takes priority over concurrent violations, which remain visible in the trace. No minimality claim applies.
- Invalid requests exit 2 without a search report. File or execution errors exit 3.

For a reported history, replay the nested `history` object with `trace`. Its digest uses the compact JSON bytes supplied to the interpreter. Reserializing with different whitespace can change the digest. Existing commands and schemas are unchanged.

Run the [recovery example](../../examples/recovery/README.md) and the [engine](../../crates/parallax-engine/tests/search.rs) and [CLI](../../crates/parallax-cli/tests/search.rs) search tests. Check a shorter bound, a successful replay without Z3, an unreachable induction counterexample and unresolved evaluations.

[Decision 0044](0044-search-compilation.md) shares compiled programs within a search. Alphabet, limits, order and first-witness rules remain unchanged.
