# 0140 · Questions with missing inputs

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product) · [First questions on 48 projects](../../benchmarks/rulebook/questions/README.md)

## Context

The [first signed-out trials](0139-first-use.md) often returned a file path when a reader needed a number. A monthly payment needs a principal, rate and term. Approval can depend on who submitted the claim. Missing data cannot safely be replaced by a typical customer or an imagined provider response.

## Interaction

* Preserve exact answers from recorded examples. For a recognized money question without an answer, find compatible operations in the authorized map. Ask which one when several fit. If all inputs are bound to one operation, request a fresh check automatically. The question itself stays in the browser. The service receives the snapshot identity, operation index and structured inputs.
* Ask for unresolved values with ordinary labels and selectors. Keep each explicit qualifier or decline the match. For a small declared category, show each available mode separately where the observation contract allows it. State and date inputs require an actual selection. Never choose a default jurisdiction, exchange rate, personal identity or provider credential.
* Field names and arithmetic can suggest units. A rate divided by 1,200 or by both 100 and 12 suggests an annual percentage. Multiplying a term by 12 suggests years. An exponent of a monthly compound factor can indicate months. Treat these as interpretations, show the actual argument values and ask about missing conventions. A different customer environment could invalidate an interpretation. A raw number has no inferred currency.
* Show **Tested** with the simulated scope wherever the code ran with synthesized inputs. A permission answer concerns one or more helper calls. Distinguish client and server results even when they agree. A fresh result can become one rule only through an explicit save or proposal. The existing independent-review and conflict policies still apply.

## Execution limits

The TypeScript adapter can generate small scenarios from the pinned source. It reuses the existing worker, trace checks, resource limits and isolated QuickJS guest. All manual and automatic runs use the same server-owned inputs contract. No customer build, browser profile or real account participates.

* For narrow approval helpers, use declared string roles and synthetic identifiers for the same or different people and departments. Reject missing types, unsupported collaborators, unrecognized fields and ambiguous bindings. Expose the approval view only when every expected case reached the operation and returned a boolean. These tests cannot establish server enforcement, actual membership or database permissions.
* For a flat calculation record, supply its declared fields. For a supported React form, preserve a named synchronous handler and run it in an isolated scope with synthetic scalar state or a typed form object. Capture exactly one state update. No render, event dispatch, hook lifecycle or persistence is observed. The handler can still depend on unrepresented conditions. A missing write, multiple writes, an unsupported value or changed binding cannot count as success.
* A financial setting read by literal name may be replaced by a string supplied to a private test double. A narrow Solid signal model uses a local value and one synchronous effect. Never read the user's browser. Show the two boolean modes if their business meanings are unknown. A manual rate is a hypothesis. This does not establish a provider's fee.
* For a supported loan result with a nested schedule, require a bounded term, at most 600 months or 50 years, and a real calendar date where requested. Observe only named, finite scalar totals through data properties. The schedule, its rows and other side effects stay unchecked. Exclude unbounded generated schedule grids. Keep other operations in the file available.
* Reconstruct the binding from each revision, including the original handler body. A stored scenario fixes how to call the operation. Future checks must execute the current code. A changed binding or missing call must produce a gap. No scenario result can establish a universal bound.

The server reads only restricted local mappings under `compilerOptions.paths` from a bounded root `tsconfig.json`. It permits single-target, root-relative wildcard paths for `@/`, `~/` or `#/` and rejects inherited or ambiguous mappings. Compiler plugins, project scripts, arbitrary URLs and parent-directory lookups are never executed. Public archive decoding retains a missing path and displays an explicit gap for a non-UTF-8 file. Retrieval and memory limits still apply. The six-file discovery order now favors calculator and approval declarations. Counts from older file rankings are historical.

For the closed-function checker, a selected domain or unit remains binding after successful parsing. If that check fails, report the requested scope as unchecked. Do not fall back to a differently sampled grid with different units. The demo must not describe a missing result with its canned example. Decode input grids as JSON data in the guest to reduce compilation overhead while keeping the existing 1.2-second interrupt and heap limits.

## Alternatives and compatibility

A broader language-model interpreter could propose hypotheses, but its prose is insufficient to select an answer or approve a result. Running a whole application would better model state while needing trusted credentials, isolation and service fixtures. Use the limited deterministic path until there is evidence for the cost and reliability of a broader approach.

Rule export **version 4** identifies generated record, form, setting and schedule bindings. Earlier rules retain their existing format and remain readable. A version 4 rule requires the matching preflight reader. Downgrading a generated binding to an older version is rejected. Refresh older maps to discover new controls. No new package or Rust dependency is required.

## Validation

From `app`, run `npm test` and `npm run build`. Focused tests cover literal choices, insufficient inputs, synthetic ownership, exact conditions, old exports, a live local checkout edit, unchanged cases, unsupported state, a stale source revision and typed schedule projection. [The browser walkthrough](../../app/README.md#questions-with-missing-inputs) includes exact prompts. Keep first attempts distinct from repeated runs after development.
