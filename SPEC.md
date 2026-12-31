# Parallax specification

**Source of truth · 2026-12-30 · Product direction and current engine contracts**

This document defines what Parallax is intended to guarantee and how we will decide whether it works. The [implementation map](docs/architecture.md) and [current CLI reference](README.md) describe the existing system. Requirements below are targets until their acceptance tests pass.

## 1. Product

**Parallax is a company’s living record of what its software does and is allowed to do.** The first screen is a behavior map of the current revision. People can ask for evidence and write rules without opening a pull request. When a person or AI changes code, the product should show every observable change it can establish in plain English, with an example executed against both versions. A human marks each change as intended or a bug. Preserve that decision, its exact scope, its author and its justification as a versioned rule that later changes must satisfy. Let coding agents check the same rules before human review. Keep the rulebook through rewrites, including across languages with independently verified mappings.

The [product specification](docs/product.md) defines the review experience and safety requirements under [decision 0121](docs/decisions/0121-living-rulebook.md). The destination is a hosted rulebook with GitHub as one integration. Start with deterministic financial operations and expand next to cloud infrastructure. This branch contains the existing Rust CLI and a TypeScript web preview with an optional GitHub App adapter. Production deployment, comprehensive enumeration, production monitoring and cross-language equivalence remain **targets**.

A complete review requires an explicit domain, comparable observations, validated mappings and a proof that the verified groups cover all differences within that scope. A replayed example establishes existence. It cannot establish completeness. Show unsupported code, missing effects, timeouts, scope exclusions and unknowns. A partial comparison can expose a bug but cannot authorize a change. Preserve affected rule identities and reasons for expired evidence. Keep industry-specific rules in reviewed policies and fixtures. Each language adapter must justify its own semantics. Measure end-to-end cost and agreement with fresh decisions before claiming savings.

Three questions share this foundation.

1. **Functional correctness** asks whether one implementation meets a stated property.
2. **Equivalence** asks whether two implementations preserve selected observations.
3. **Intentional change** asks whether a difference is authorized, correct where permitted, and absent everywhere else in scope. Lead with this question.

A result covers a particular claim, translation, input domain, environment and assumptions. No general guarantee of program correctness follows. A proof of the wrong requirement can still be valid. Review, tests, fuzzing and simulation remain useful.

**TypeScript product track.** The [web app](app/README.md) runs alongside the CLI. [Decision 0122](docs/decisions/0122-typescript-playground.md) starts with finite comparisons of isolated TypeScript functions and exact regression examples. The product stages below are targets beyond this narrower implementation. The Rust engine and all existing approval and evidence contracts remain independent.

[Snapshot rule status](docs/decisions/0127-snapshot-health.md) compares exact expectations and verified limits against the displayed map revision. A mismatch can be visible before any pull request. Missing examples, changed scenarios and unsupported claims stay unchecked. Reviewing all generated samples does not grant a general passing check.

[Partial observations](docs/decisions/0128-partial-observations.md) retain common generated inputs only after strict subset replay. Report every omitted input as unchecked. No omitted input counts as agreement or satisfies an approved rule.

[Answers and rules](docs/decisions/0129-answers-and-rules.md) link a scoped example to its applicable expectations. A general limit requires a matching field and domain. The human decision is separate from evidence that the implementation satisfies it.

[The optional Codex Stop hook](docs/decisions/0130-codex-stop.md) runs the local TypeScript preflight on a selected checkout against a fixed commit and external rule export. A failure requests at most one additional pass. It has no approval authority.

[Typed calls](docs/decisions/0131-typed-calls.md) · Use bounded, traced receiver and record examples while retaining unresolved inputs.

[Numeric limits in modules](docs/decisions/0132-numeric-limits.md) · Distinguish tested inputs and lower or upper bounds on an isolated integer declaration.

[Structured test inputs](docs/decisions/0133-literal-inputs.md) · Replay documented literal argument trees with exact scenario identity and bounded record observations.

[Boundaries and exact integer calls](docs/decisions/0134-boundary-inputs.md) · Check adjacent rounding values, imported records, anonymous defaults and exact BigInt arguments.

[Larger public repositories](docs/decisions/0135-large-maps.md) · Read selected public files at an immutable GitHub revision when an archive exceeds the bounded download.

[Test setup replay](docs/decisions/0136-test-setups.md) · Run a bounded setup and require the exact selected operation and assertion result on each revision.

[Local offline dependency replay](docs/decisions/0137-native-cases.md) · Replay a reviewed package pack in an isolated owner-selected container with no release authority.

[Test-linked operation discovery](docs/decisions/0138-test-discovery.md) · Check a bounded set of further source files from a pinned map and retain active rule scenarios through refresh.

[From a question to one checked rule](docs/decisions/0139-first-use.md) · Rank observed behavior, separate source clues from results and replay a chosen input against a pinned module before accepting its rule.

[Questions with missing inputs](docs/decisions/0140-assumptions.md) · Recheck fully specified calculations, ask for missing inputs and mark simulated decisions separately from live application behavior.

For an explicitly configured closed function, a failed check of the requested inputs cannot be replaced by a smaller automatic grid. Preserve its units and show the missing result.

The [ten-project Codex harness trial](benchmarks/rulebook/agent/README.md) is experimental evidence only. Four additional correct answers fell short of the preselected threshold. Automated agent onboarding remains unvalidated.

[Personal Codex fallback](docs/decisions/0141-personal-planner.md) is available for unanswered finance questions in a paired public-repository preview. The agent proposes a call. A human reviews the stand-ins, the sandbox supplies a tested result and a separate decision can save an exact expectation. [Independent review](benchmarks/rulebook/automatic/README.md) accepted two of ten cases outright and one conditionally. It flagged a misleading interpretation. Broad automatic onboarding remains unvalidated.

The [guided loan demo](docs/decisions/0142-loan-demo.md) reads a pinned public calculator. Review simulated form inputs, run the real payment handler, save one exact example and replay the rule against a temporary rounding edit or the original file. This session-scoped walkthrough uses a prepared binding, requires no planner and cannot publish a check.

The [web workspace](docs/decisions/0143-workspace.md) separates the behavior map, questions and repository setup. The [screen checklist](docs/interface-review.md) covers first use, evidence labels, approval steps and recovery on desktop and mobile. Presentation changes cannot promote an example to a proof.

## 2. Current implementation

Parallax 0.1.0 uses Rust 1.88 and four packages, `parallax-engine`, `parallax-cli`, `parallax-rust` and `parallax-agents`. The executable is `parallax`. The [name change](docs/decisions/0011-parallax.md) preserves model and report v1, CLI flags, exit codes and proof behavior. The [migration](docs/milestone-0.md) retires previous commands and evidence. The [current interface](README.md) supports local models and restricted Rust pairs.

| Command | Contract |
| --- | --- |
| `induct --spec FILE --model FILE --system FILE` | Check the reviewed claims and a supplied invariant at initialization and across every modeled step. Supports `--format`, `--timeout-ms` and [opt-in v2](docs/state-replay.md#reuse-proofs-under-one-fixed-system) with `--cache-dir` and optional `--fresh`. Add `--baseline-spec FILE --baseline-system FILE` for [reviewed induction](docs/state-review.md#require-the-review-before-induction). |
| `search --spec FILE --model FILE --system FILE --alphabet FILE --depth N` | [Bounded diagnostic](docs/decisions/0022-bounded-search.md) over 1–16 event assignments and depth 0–16, up to 4,096 histories. Exit 0 on discovery or exhaustion, 2 for incomplete or invalid searches. |
| `trace --replacement FILE --spec FILE --model FILE --system FILE --history FILE` | [Compare two complete traces](docs/trace-comparison.md) from independent resets. Cannot combine with `--reduce`. |
| `trace --reduce --spec FILE --model FILE --system FILE --history FILE` | [Remove loops](docs/trace-reduction.md) from an observed failure. Exit 0 for reproduction or no failure, 2 for invalid or incomplete traces and 3 for file errors or replay disagreement. |
| `trace --spec FILE --model FILE --system FILE --history FILE` | Evaluate a finite history from reset, limited to 256 events and 32,768 observations. Exit 0 for a completed diagnostic, including any demonstrated violations, 2 for invalid or stopped traces. No universal proof or release authority. |
| `discover-revisions --base REV --candidate REV --wiring PATH --module PATH` | [Compare committed modules](docs/assembly.md#compare-committed-modules) using base wiring. Repeat `--module`. Add `--caller PATH` and optional `--candidate-caller PATH` for v2. Optional `--repo`, `--candidate-module` list and `--timeout-ms`. |
| `discover --before FILE --after FILE` | Compare typed call dependencies with two fresh runs. Optional `--expected FILE` and `--timeout-ms`. |
| `history archive --dir DIR --revision ID --spec FILE --model FILE --report FILE` | Audit and publish a no-clobber model snapshot. Reject any Rust source flag in model mode before file access. |
| `history archive --dir DIR --revision ID --spec FILE --model FILE --system FILE --report FILE` | Audit and publish a no-clobber [induction snapshot](docs/history.md#replay-an-induction-history). Replay with `--include-state`. |
| `history archive --dir DIR --revision ID --spec FILE --base FILE --candidate FILE --report FILE` | Audit and publish a no-clobber Rust comparison snapshot. Replay with `--include-source`. |
| `history replay --dir DIR --revision ID` | Recheck up to 32 distinct explicit revision labels in supplied order. |
| `graph --graph FILE` | Verify a [typed call graph](docs/decisions/0023-call-graphs.md) with fresh prerequisites by default. Optional `--share-callees` selects v2. Supports `--refine`, `--cache-dir`, `--fresh`, `--timeout-ms` and `--format`. |
| `assemble --wiring FILE --module FILE` | Resolve up to sixteen [modules](docs/assembly.md) into deterministic graph v1. Repeat `--module` or use `--identity` instead of wiring for one module. |
| `compose --contract FILE --callee FILE --caller FILE` | Check a single modeled call. Reprove both prerequisites. Allow downstream `--cache-dir`, `--fresh`, optional `--refine`, `--format` and `--timeout-ms`. |
| `revisions --fallible --base REV --candidate REV --spec PATH --path PATH` | [Committed Result methods](docs/fallible-rust.md#compare-commits-under-the-base-policy). Optional `--trait-file PATH`, `--candidate-path`, `--repo`, `--timeout-ms` and `--audit FILE`. Excludes `--ci`. |
| `init-check --path PATH --id ID` | [Unapproved equivalence draft](docs/repository.md#draft-a-first-check). Optional `--repo DIR`, `--base REV` (default HEAD) and `--trait-file PATH`. JSON to stdout. Exit 0 for a valid draft, 2 for invalid inputs or unsupported source and 3 for tool failures. |
| `check-repo --base REV --candidate REV` | [Repository checks](docs/repository.md). Base `.parallax.json` or `--config PATH`. Optional `--repo DIR`, `--format text` or `--format json`, `--timeout-ms` and `--audit FILE`. |
| `revisions --base REV --candidate REV --spec PATH --path PATH` | [Git comparison](docs/revisions.md) using the base policy. JSON v1. Optional `--candidate-path`, `--repo`, `--timeout-ms`, [`--ci`](docs/ci.md) and [`--audit FILE`](docs/git-audit.md). |
| `compare --spec FILE --base FILE --candidate FILE` | Compare two restricted Rust functions, using fresh Z3 queries and compiled replay. Supports `--baseline-spec`, `--timeout-ms` and `--format`. |
| `replay --spec FILE --base FILE --candidate FILE --inputs JSON` | Compile and evaluate one assignment on both functions, without a solver. |
| `doctor` | Exercise real Z3 satisfiable and unsatisfiable queries and witness retrieval. |
| `verify --spec FILE --model FILE` | Check every requirement under the strict exit policy. Default text or `--format json`. Each query has `--timeout-ms 5000` by default. Zero exhausts the budget. The Z3 version probe has a separate five-second deadline. |
| `replay-evidence --report FILE --spec FILE --model FILE` | Audit conclusive model-only v1 or v2 JSON with a fresh local solver. Supports `--timeout-ms` (expected original budget, default 5000) and text or JSON output. |
| `replay-evidence --report FILE --spec FILE --model FILE --system FILE` | Rebuild the [induction obligations](docs/state-replay.md) from the original inputs. Require the expected timeout and conclusive v1 or v2 evidence. Supply both baseline files for reviewed evidence. |
| `replay-evidence --report FILE --spec FILE --base FILE --candidate FILE` | Recheck [plain Rust comparisons](docs/source-replay.md) including the compiled observations. |
| `replay-evidence` with review flags | [Reviewed replay](docs/reviewed-replay.md) accepts `--baseline-spec FILE` for models and Rust pairs. Models also accept `--approval-record FILE` and the optional pair `--approval-policy FILE --approval-signature FILE`. |
| `replay-evidence --report FILE --contract FILE --callee FILE --caller FILE` | Recheck [single-call composition](docs/composition-replay.md) using the original refinement choice. Accept `--refine`. |
| `replay-evidence --graph FILE --report FILE` | [Audit graph evidence](docs/graph-replay.md) in dependency order. Require `--share-callees` for v2 only. Supply the expected `--refine` and `--timeout-ms` settings. |
| `review-spec --baseline-spec FILE --spec FILE` | Add `--audit FILE` for [saved reviews](docs/policy-replay.md). Compare against a separately trusted revision. For [state review](docs/state-review.md) supply `--baseline-system FILE --system FILE`. Use `--base REV --candidate REV` and optional `--repo DIR` for committed paths. Exit 0 for retained approval, 2 for invalid or changed requirements, 3 for execution failures. Text or JSON, same timeout option. |
| `impact --spec FILE --before FILE --after FILE` | Compare two fresh runs, optionally using `--system FILE`. Choose local `--after-spec FILE` or [Git selection](docs/incremental-verification.md#compare-models-at-two-git-revisions) with `--base REV --candidate REV [--repo DIR]`. Report dependency paths, predictions, actual outcomes and solver query counts. Text by default, `--format json` for diagnostic v1. |
| `evaluate --spec FILE --model FILE --inputs JSON` | Run one assignment offline. Input values are decimal or Boolean strings. Undefined observations are null. |
| `approval-message --spec FILE --model FILE --approval-record FILE --approval-policy FILE` | Validate inputs and emit exact signing bytes. No keys or solver required beyond the public policy. |
| `approval-identity --spec FILE --model FILE` | Compute exact digests for an independent review. No approval or solver call. Reject invalid pairs with exit 2. |
| `check-module --root DIR --contract NAME --observations FILE` | [Reviewed module compatibility](docs/module-profiles.md). Select `identity`, `amounts`, `percentage`, `percentage-rule` or `percentage-json`. Fixed source inventory and independent native observations. Optional `--timeout-ms` and `--audit FILE`. No release authority. |
| `compare-results --spec FILE --base FILE --candidate FILE` | [Fallible Rust methods](docs/fallible-rust.md). Local JSON diagnostic with optional `--trait-file FILE`, `--timeout-ms` or `--audit FILE`. |
| `check-graph-sources --graph FILE --caller FILE --helper ID=PATH ...` | [Check the graph, caller and all selected functions](docs/graph-sources.md). Optional `--timeout-ms` and `--audit FILE`. Local v1 or Git v2 with `--base REF --candidate REF [--repo DIR]`. |
| `check-helper --graph FILE --site NAME --source FILE` | [Compare a restricted helper](docs/rust-helper.md) to its modeled graph body. Optional `--timeout-ms` and `--audit FILE`. JSON v1 diagnostic. |
| `inspect-calls --source FILE --graph FILE` | [Compare a straight-line Rust caller](docs/rust-calls.md) to explicit graph wiring. Exit 0 on a match, 2 for differences or unsupported inputs, 3 for file errors. |
| `inspect-rust --spec FILE --source FILE` | Inspect one restricted function, its arithmetic and comparison sites. Use `--inputs JSON` for v3 path results. Add [`--spans`](docs/expression-spans.md) for v2 branch guards and exact expression ranges. Exit 2 for an unsupported function or invalid signature. |
| `draft --context FILE` | Choose `--recorded FILE --critique FILE`, `--session DIR [--retain-ids PREVIOUS_PROPOSAL]` or explicit `--codex`. Session mode also accepts `--revise PROPOSAL --previous-context FILE` instead of ID-only retention. Validate an unapproved manifest and contrasting examples. Keep the critique separate. |
| `compare-drafts --before FILE --before-context FILE --after FILE --after-context FILE` | [Compare unapproved proposals](docs/agents.md#compare-two-drafts) locally. JSON v1. Optional `--timeout-ms`. |
| `advise-rust --spec FILE --base FILE --candidate FILE --id ID` | [Check a Rust operator edit](docs/rust-advice.md) with `--session DIR`, `--recorded FILE` or explicit `--codex`. Optional `--focus-witness` for sessions and direct requests. Add `--audit FILE` only with a recording. JSON v1. Supports `--timeout-ms`. |
| `advise --spec FILE --model FILE --id ID` | Choose `--recorded FILE`, `--session DIR` or explicit `--codex`. Freeze the original attempt, then check a proposed split or repair. Optional `--audit FILE` requires a recording. Add `--system FILE` for state advice v2. |
| `check-split --spec FILE --model FILE --plan FILE` | Prove coverage, each feasible case and the complete original manifest. Optional `--audit FILE` and `--system FILE` (v2). |
| `check-repair --spec FILE --model FILE --replacement FILE` | Check one changed binding, replay the original violations and reverify all claims. Optional `--audit FILE` and `--system FILE` (v2). |
| `review FILE` | Pass `--session DIR` for a local reviewer request or use direct draft-only [Codex review](docs/agents.md) through local ChatGPT login. No API fallback. Limit input to 16 KiB, response to 64 KiB and the direct invocation to 120 seconds. |

The CLI limits each spec and model to 1 MiB. Read failures and size violations return 3. Invalid manifest syntax returns 2 with a diagnostic before a verification report can be constructed. Unsupported models and type errors leave every declared claim unsupported. Invalid CLI arguments use exit 2. `verify`, `compare`, `compose`, `graph` and `induct` apply the strict release decision to their respective targets. The impact diagnostic returns 0 on complete comparisons, including a confirmed regression, 2 on incomplete comparisons and 3 on tool failures or a contradicted prediction. Evidence replay, review, search and trace exits are defined above. Other diagnostic commands return 0 for successful execution, 3 on execution errors.

## 3. Requirements and change semantics

For model verification, both observations come from a single typed calculation. Every invocation validates the full manifest. Dependency diagnostics compare two complete runs. The optional `verify --baseline-spec FILE` gate compares the trusted and proposed specifications before checking the model. A blocked proposal cannot produce a release decision. The optional `verify --cache-dir DIR` uses isolated queries and emits report v2. `--fresh` requires this flag and runs the solver even on a validated hit. Both modes still validate the entire input, run the solver version probe and enforce current approval policy.

### Restricted Rust

[Fallible Rust v1](docs/decisions/0113-fallible-rust.md) compares two complete 16 KiB wrapper units with a matching inherent or local trait method. Bind the first of 1–16 u64 fields to the receiver. Use raw bits for i64. Keep success and payload separate in base_ok, base_bits, candidate_ok, candidate_bits order. Admit checked add and subtract, typed comparisons, complete branches and unit errors. Require compiled agreement on solver samples for conclusive outcomes. Audit the exact context and recheck saved and fresh assignments. No release authority. Existing grammars remain unchanged.

[Private helper methods](docs/decisions/0115-fallible-helpers.md) extend fallible comparisons to eight private methods and 32 expanded tail calls per side. Reject unvisited bodies, cycles and ambiguous moves. Rebuild both ordered call sequences for v2 source replay. Keep single-method v1 checks unchanged.

[Custom errors](docs/decisions/0116-custom-errors.md) add one explicit u64 error output per side. Use v3 for a shared local enum with unique decimal discriminants from 1 to 255 and zero on success. Reject changed mappings. Compile and audit every observed code.

[External trait declarations](docs/decisions/0117-external-trait.md) use an optional --trait-file in compare-results or revisions --fallible. Require one Sized trait with one associated Error and one Result method. Compile the declaration independently as the contract library. Bind the file and compiler inputs in v4 source evidence and the base-owned declaration in Git v2. Rebuild and replay with caller-selected inputs.

[Repository checks](docs/decisions/0118-repository-checks.md) read a trusted base configuration and run every listed scalar and fallible Git comparison. Report uncovered changed Rust paths and edits to protected inputs. Require full ordered coverage and valid nested evidence to replay. The aggregate is diagnostic only.

[Starter checks](docs/decisions/0119-init-check.md) infer the ordered signature of a selected committed Rust source, validate the full comparison grammar and propose an unapproved equality for each output. Print repository_draft v1 JSON only. No file edits, solver execution or provider requests.

[Repository graph checks](docs/decisions/0120-repository-graphs.md) allow kind graph with explicit contract IDs and candidate paths. Retain the existing caller inspection and every compiled helper check. Emit repository_check v2 for these lists and require full nested graph audit. Keep non-graph lists on v1.

[Review workspaces](docs/decisions/0123-review-workspace.md) add browser-isolated sample reviews and an optional GitHub App adapter. Preserve new decisions on exact reviewed inputs and recheck them against subsequent changes. No new Rust approval or evidence semantics.

[Language adapters](docs/decisions/0124-language-adapters.md) allow a review to start on any repository with local Git or a GitHub PR. TypeScript is the first automatic adapter. Rules, reviews, snapshots and evidence must remain language neutral. Label model-scoped proof, concrete tests and unverified functions separately. A missing dependency, side effect or unknown mapping cannot imply equivalence. No coverage of every project is claimed.

[Scenario replay](docs/decisions/0125-scenario-replay.md) requires a shared input to reach a nested body and unchanged observations with instrumentation. Disclose test doubles and projected results separately from proofs.

[Current behavior](docs/decisions/0126-current-behavior.md) is indexed by repository revision, with coverage and gaps visible before a PR. Only a supported observation or independently checked model bound can back a factual answer. A human can write a scoped rule without a code change. Verify it again during preflight and repository review.

[Reviewed module translation](docs/decisions/0107-module-identity.md) is separate from executable Rust. Check the fixed source inventory, typed wrapper, selected inherent and trait methods, associated result and return arms before translating. Require three independent identity claims over all signed 64-bit patterns and agreement with the selected native sample. The 1 MiB per-file limit applies only to this pinned input path. Do not execute modules or generalize these claims to unreviewed code. Version 1 reports have no release authority.

[Amount specialization](docs/decisions/0108-amount-specialization.md) checks the seven published amount conversions at their fixed inputs. Derive currency branches and scale operations from the reviewed source. Preserve exact ASCII or binary64 outputs and check the reverse result. Use the locked decimal primitives and a separate expected table. Verify every listed row and leave unlisted indices undefined. These obligations do not quantify over arbitrary amounts.

[Percentage specialization](docs/decisions/0109-percentage-examples.md) checks ten published direct constructor examples. Preserve the const precision, raw string, inclusive bounds, success or failure status and exact binary64 value or expected error context. No JSON deserialization or application of the rate follows from those examples.

[The general percentage rule](docs/decisions/0110-percentage-rule.md) verifies the constructor decision, returned bit pattern on success and rejection context over every post-parse summary at every u8 precision. Assume deterministic parsing, the specified string summaries and normal termination. Distinguish negative zero from negative nonzero values. Keep native checks limited to the published calls.

[Single-entry percentage JSON](docs/decisions/0112-percentage-json.md) verifies key selection, exact successful bits and distinct invalid-value and missing-key outcomes under declared Serde assumptions. Independently compare the ordered tags and payloads of the 10,006 published calls. No general claim about all JSON, duplicate keys, error wording or the numeric normalization library. The [optional integration test](docs/module-profiles.md#recheck-all-five-profiles-together) exercises all 27 reviewed claims and 54 replay queries with independently generated records.

[Full module replay](docs/decisions/0111-module-replay.md) regenerates the translation and checks the exact selected source inventory, scope, observation record, generated model and specification, then audits all solver queries without executing submitted source. Accept complete reports up to 16 MiB. Retain original outcomes separately and give the replay no release authority.

[Unsupported source diagnostics](docs/decisions/0106-rust-input-diagnostics.md) identify the rejected item or signature at its original location. Never extract a nested method or substitute a different type automatically.

Inspection v2 keeps the v1 diagnostic and adds source-order expression IDs, half-open byte ranges, one-based line and column positions, enclosing conditions and links to arithmetic observations. Inspect only functions that pass the restricted grammar. A recorded branch condition need not be feasible. Neither inspection mode provides proof evidence.

[Inspection v3](docs/decisions/0073-inspection-inputs.md) keeps v2 expression ranges and adds a single interpreted assignment. Require exactly one string value for each declared input. Report the normalized inputs, output, selected scale index and one true, false or skipped result per physical comparison. Cross-check the selected result with the checked interpreter. No compiler, solver or release authority.

[Decision 0015](docs/decisions/0015-restricted-rust.md) defines the supported grammar, lossless conversions and replay contract. Separate sources share the same typed inputs. Output order is baseline then candidate. Reject unsupported behavior before compiling. Require compiled agreement on conclusive assignments before crediting source results. A model result alone cannot establish source correspondence. Arbitrary crates, side effects, panics, lossy casts and unchecked overflow are outside this frontend.

[Git revisions](docs/decisions/0030-git-revisions.md) resolve exact refs or full commit IDs using trusted local Git metadata. Read only regular blobs from the resolved commits. Read policy exclusively from the base and run the same restricted source comparison without a checkout. Preserve decisions and nested evidence. Report unresolved inputs with exit 2 and tool failures with exit 3.

[Fallible revisions](docs/decisions/0114-fallible-revisions.md) reuse the exact Git selection with distinct v1 JSON targets git_fallible_rust and git_fallible_replay. Verify all three objects and the outer outcome before nested source replay. No release authority.

[Conditional returns](docs/decisions/0024-branch-returns.md) allow at most eight `if` expressions per path, including `else if`. Require total leaves (decimal literals, u64 parameters or lossless fixed scales) and complete branches. Preserve the existing top-level factor local. Reject unsupported arithmetic, trailing tokens and new locals in every branch, including dead code. Check lowered behavior against compiled boundary and seeded examples and replay a threshold regression.

[Guard expressions](docs/decisions/0057-rust-guards.md) compare a u64 parameter with an unsuffixed decimal u64 literal using `<`, `<=`, `>`, `>=`, `==` or `!=`. A Boolean parameter may be negated once. [Chained guards](docs/decisions/0067-chained-guards.md) admit one to four terms joined exclusively by `&&` or exclusively by `||`. The first may be a Boolean parameter, its negation or an unsigned comparison. Later terms must be unsigned comparisons. Apply the same rules to a local factor. Preserve source operators and left-to-right short-circuit guards in inspection. New paired reports identify the frontend as `0.1.0+chains.1`. Replay `0.1.0+guards.1` and `0.1.0+branches.1` only with their original predicate grammars. Keep the history settings boundary between versions.

[Standalone helper methods](docs/decisions/0086-helper-methods.md) use `0.1.0+methods.1` only for an entire function body of `x.div_ceil(d)` or `x.saturating_add(y)`, with u64 parameters x and y and a positive unsuffixed decimal u64 literal d. Widen before rounding up, clamp only overflowing sums to u64::MAX and reject all additional syntax. Ordinary helpers retain `0.1.0+chains.1`. Derive the version from the supplied source on replay. Paired checks, inspection and repair exclude both methods.

Optional [CI output](docs/decisions/0033-ci.md) wraps the Git report in `git_revisions_ci` v1. Keep decision and exit codes unchanged. Include a readable summary, replay arguments and deduplicated annotations bound to candidate locations when available. Never publish directly from the verifier.

### Model version 1

The [v1 contract](docs/model-format.md) defines the supported expression language and evidence. The engine accepts a separate manifest and computation. Inputs are independent full-width unsigned integers and booleans. Arithmetic is checked after every operation. Branches are lazy, Boolean operators strict. Guards must be feasible and cannot reference implementation outputs. A proof requires a replayed feasibility sample and an unsatisfiable violation query. A concrete replay must confirm any reported violation.

The current engine emits one attempt per manifest entry, with file hashes, model scope, typed interface, exact formulas, solver version, timeout, query times and witness inputs. It trusts file approval flags. Authenticated approval, source locations, compiler metadata, resource accounting and independent proof certificates are outside this milestone.

### Approval

Optional `verify --approval-record FILE` requires a separately trusted [review record](docs/decisions/0028-approval-records.md) for these exact manifest and model bytes. Check independent reviewer and author handles, rationale, the complete typed manifest and all approval flags before baseline review, cache lookup and solving. Exit 2 if rejected, 3 on file errors. Wrap successful checks and subsequent results under JSON target `approved_model` v1. Even a matching record cannot promote a draft, authenticate authorship or override the original release policy.

[Signed review](docs/signed-approvals.md) adds `--approval-policy FILE --approval-signature FILE` together with `--approval-record`. Bind exact policy and review bytes to the detached Ed25519 signature. Require canonical role assignments, distinct valid public keys, an active time window and no revocation. Reject mismatches before cache and solver lookup. Emit `signed_model` v1 with the authorization, receipt, review and verification results. Existing unsigned v1 modes remain available. The caller protects the policy, verifier, flags and clock, enforces the current revision, and establishes independent control of the two identities.

[Git policy review](docs/decisions/0072-git-policy.md) compares the original committed manifest at the base selector with the proposed manifest at the candidate selector. Use independently selected paths, no checkout and the same Git limits as source verification. Keep both file identities when available and the entire specification review in `git_spec_review` v1. Never replace the protected source policy with the candidate manifest.

[Policy review replay](docs/decisions/0081-policy-replay.md) rebuilds local or committed comparisons under caller-selected inputs and timeout. Require a nonempty required set, comparable context, all structural fields and conclusive checks. Reproduce each saved symbolic observation before repeating the original solver questions. Require the exact committed object identities for Git review. Exit 0 on agreement, preserving the original review decision, 2 on invalid or inconclusive evidence and 3 on execution failure or a contradiction. No approval or release authority.

**Current trust boundary.** Plain `verify` assumes a trusted v1 manifest. For proposed revisions supply a baseline from a protected source. Compare every ID and its reachable definitions against this baseline. Changes require independent review even when the proposal claims approval, is logically equivalent, or changes only an advisory entry. The caller controls baseline provenance. A guard or assertion witness uses symbolic observations shared by both contracts. Preserve deleted IDs and unresolved comparisons.

**Local approval and product authority.** The following delegation applies to local development and examples. In the proposed hosted rulebook only an authorized independent human can approve a behavior or change its scope. Agent drafts and existing local approvals confer no hosted authority.

A versioned manifest must identify each requirement by stable ID and revision, origin and source span, scope, domain, formal expression, assumptions, observed outputs and effects, required or advisory status, and approval state. A reviewed file committed to the repository suffices for the demo. An [independent agent](docs/decisions/0018-delegated-review.md) may approve new requirements using its own judgment. Record the reviewed scope and rationale. An author cannot supply that independent review.

Track requirement edits separately from implementation edits. Show the old and new claims and examples around important boundaries. Require review when narrowing a domain, strengthening a precondition, weakening a guarantee, expanding permitted changes, deleting a claim or adding assumptions. Check implication when supported. An inconclusive comparison requires visible review.

Models may propose claims, lemmas, examples, splits or repairs. Keep proposals exploratory until independently approved. An agent cannot approve its own revised goal. A proof split must establish that its subgoals jointly imply the original claim and must discharge each required subgoal. Preserve the original goal and every attempt.

### Paired obligations

Let `X` be the declared input domain, `P` the baseline, `Q` the candidate, `D` the approved change region and `R` the required relationship there. Observations include every declared effect and execution error. Quantify over **every** input in `X`.

| Scope | Required relationship |
| --- | --- |
| Outside the change | `¬D(x) ⇒ observe(Q,x) = observe(P,x)` |
| Inside the change | `D(x) ⇒ R(x, observe(P,x), observe(Q,x))` |
| Throughout the domain | Independently stated candidate invariants hold. Check baseline obligations separately. |

Check that assumptions are consistent and relevant regions feasible. A vacuous result cannot silently discharge an intended case. Preserve both versions' input, output and error semantics. Reject unmodeled behavior with a source location.

### Reference case

One USD transaction uses unsigned 64-bit cents and prior settled monthly volume, plus an enterprise flag. No fixed fee or external state. The old rate is 290 basis points. Exactly when enterprise is true and volume exceeds 100,000,000 cents, use 250. Widen to unsigned 128-bit before multiplying, divide by 10,000 rounding down and return unsigned 64-bit cents.

| ID | Approved target for the demo |
| --- | --- |
| FEE-01 | Preserve the old fee outside the change region. |
| FEE-02 | Inside it, return floor(amount × 250 / 10,000). |
| FEE-03 | Independently check the old fee against floor(amount × 290 / 10,000) everywhere. Distinguish a faulty baseline. |
| FEE-04 | The new fee never exceeds the amount or the old fee. Equality is allowed. |
| FEE-05 | Both versions terminate without overflow, invalid arithmetic or panic under the modeled semantics. |

The [fixture design](docs/fees.md) specifies golden examples, mutations, translation checks and source verification targets. Keep the reference independent of the candidate.

The [offline review walkthrough](docs/fee-review.md) must detect the weakened policy and compiled threshold failure separately, replay both Git checks and the recorded edit, and identify the actual corrected source as a fix under the same baseline. Keep diagnostic success distinct from release decisions.

## 4. Evidence and release policy

Start from the full manifest. Associate attempts with the exact requirement revision, encoding and assumptions. Several candidate attempts may address one requirement. A successful attempt for one ID gives no credit to another. Distinguish requirements, generated obligations and attempts in reports.

| Outcome | Meaning | Strict treatment |
| --- | --- | --- |
| Proven | Established throughout the declared domain under recorded semantics | Satisfies this obligation |
| Bounded | Additional exploration or execution limit | Incomplete for a broader claim |
| Refuted | Validated witness violating the claim | Required violation |
| Unknown | Timeout, inconclusive result, unconfirmed witness or unresolved analysis | Incomplete |
| Unsupported | Unsupported code or property semantics | Incomplete with location |
| Not run | Missing, disabled, skipped or out of budget | Incomplete with reason |
| Infrastructure error | Dependency failure, tool crash or malformed response | Execution failure |

Exhausting the full declared machine integer domain can prove a claim about that domain. Sampling values, reducing a range for convenience or unrolling a general loop introduces further limits. Always display bounds and assumptions.

**Strict exit policy**, evaluated in the order shown. See the current CLI reference for existing behavior.

| Priority and code | Condition |
| --- | --- |
| 3 | Infrastructure failure or inconsistent definitive evidence for the same claim and semantics |
| 1 | At least one approved required claim has a confirmed violation |
| 2 | No required claims, missing approval, incomplete coverage or unresolved required work |
| 0 | A nonempty approved required set is completely proven with no higher-priority condition |

Preserve every outcome for mixed runs. A valid alternative proof of the identical claim can resolve an inconclusive attempt. Keep advisory results visible and separate from required coverage. Treat contradictory definitive evidence as an investigation. Never convert unsupported analysis into test-only success. Use one deterministic evaluator across text, JSON, CI and agent integrations. Keep non-verifying commands such as listing applicable checks separate.

[Cross-claim consistency](docs/decisions/0069-cross-claim.md) checks all observed feasibility and violation assignments in a single model report against every proof, including restored proof samples. An undefined guard or active false or undefined assertion contradicts a proof. Preserve its queries and the conflicting assignment, identify the supplying claim and purpose, quarantine the approved cache key if caching is active and exit 3. Keep all other outcomes. A sample never grants positive proof credit.

### Evidence contract

Bind every result to source and spec identities, relevant spans, build flags, compiler and frontend versions, environment, dependencies, assumptions, bounds, solver version and settings, exact query or proof reference, elapsed time and resource usage. Retain witnesses and reproduction commands. Show the overall decision first, then failing or open IDs, inputs and observations, scope and replay instructions. Version the machine-readable artifact.

Record **integrity checking** of referenced content, **solver replay** of saved queries and **independent certificate checking** separately. Hashes establish identity. Replaying the same encoding leaves translation correctness in the trusted base. Spell out trusted components and missing evidence for each backend.

### Model evidence replay

Accept at most 16 MiB of report JSON and 1 MiB per original input. Identify both input byte streams, engine and solver versions, verifier settings, manifest order, policy outcome, query text, statuses, assignments and concrete witnesses. Require complete conclusive results for every attempted model stage. Regenerate the exact SMT from the inputs before any solver replay. Reject unsupported versions, incomplete claims, malformed or inconsistent evidence and duplicate object keys. Never execute supplied solver commands.

Reject saved assignments that contradict any proof in their model report before fresh queries, with exit 2. Treat a new conflicting assignment during replay as a solver disagreement with exit 3.

Report integrity, assignment and witness reproduction, fresh query agreement and certificate availability separately. Accept alternate satisfying assignments when replay confirms the same obligation. Retain both the saved verification decision and the diagnostic result. Exit 0 for a consistent replay including a confirmed refutation, 2 for invalid or inconclusive evidence, 3 for execution failures or contradictory definitive solver answers. No release authority, origin authentication or independent certificate checking. Timings and historical cache metadata are descriptive and cannot independently establish integrity.

For reviewed model and source reports, reconstruct the exact successful baseline review and require the same approval inputs as the original invocation. Validate a model receipt against both reviewed files. For a signed report require the original signature, unchanged current protected policy and authorization both now and at the claimed check time, which cannot be in the future. The timestamp is descriptive. Recheck the entire wrapper and nested evidence. Reject missing, mismatched or incompatible checks. The `reviewed_evidence_replay` v1 diagnostic separates baseline, record and authorization matches from the nested audit. A rejected review has no proof to replay.

For plain `restricted_rust` v1, require the exact source pair (up to 16 KiB each) and original specification. Reconstruct the translated model, verify its v1 evidence, regenerate the harness from checked assignments and repeat compiled observations with matching compiler identity, flags and digest. For `single_call_contract` v1, regenerate the implementation and call-site obligations before any caller proof. Check the entire blocked list or replay the abstract caller with its original obligation identity. Require a concrete stage exactly when an abstract failure meets `--refine`. Recompute the outer decision and reject missing or extra stages. All replay modes require caller-supplied original settings. A successful diagnostic preserves any recorded violation.

[State policy review](docs/decisions/0096-state-review.md) compares the full generated manifests and separately compares both typed systems. Reject retention on any change to the ordered state or event inputs, invariant, version, revision or approval, even with identical generated claims. Bind both original pairs and regenerate differences before auditing the nested symbolic review. A reproduced review requirement remains pending. The v1 diagnostics have no release authority.

[Committed state policy review](docs/decisions/0103-committed-state-review.md) reads both original documents at the base and both proposals at the candidate. Require all policy paths and both selectors. Bind every commit, path, blob and content digest in the v1 wrapper and check those identities before nested replay. The candidate cannot supply the independent baseline.

[Reviewed induction](docs/decisions/0097-reviewed-induction.md) requires both independently trusted baseline documents, retains the complete review and prevents verification and proof-store access if approval cannot carry over. Use the same proposed bytes for review and induction. Replay the combined v1 wrapper only after reconstructing a retained review, then recheck the entire nested induction with no store access. A rejected review cannot supply proof evidence.

For `state_invariant` v1 reconstruct the expanded specification with `IND-BASE` and `IND-STEP` from the caller's exact specification and system. Check the model identity, embedded system, top-level exit and complete fresh v1 evidence including the generated claims. Reject mixed versions, reviewed wrappers, changed settings, mismatches or an expanded manifest over the replay limit. Emit `state_evidence_replay` v1 with the saved decision separate from the diagnostic. A failing step need not be reachable from reset.

[Cached induction](docs/decisions/0095-state-cache.md) emits `state_invariant` v2 with a v2 isolated report only on explicit store selection. Include the exact system digest in every key, keep ordinary model keys separate and apply the existing proof validation and conflict rules. The expanded specification and original inputs must each fit 1 MiB. Reconstruct all isolated keys and recheck every claim without cache access on audit and history replay. Preserve v1 by default.

For Git comparisons, require selectors, paths and budget from the caller and re-resolve the protected base policy and both sources. Verify exact commit, path, blob and byte identities and require a complete source replay. In CI mode reconstruct the summary, annotations and replay arguments. Never use saved commands to select or execute inputs. Preserve the saved decision separately from the diagnostic.

For `call_graph` v1 and v2, reconstruct typed edges, names, argument order, implementation and contract identities, and every concrete site including transitive dependencies. Require every prerequisite even when a site fails. Check the exact blocked list or the abstract and any required concrete stages. No proof store is needed for replay. In v2 reconstruct the complete origin map and require each copied implementation report to equal its original. Audit every implementation independently, including copies.

[Local history](docs/history.md) preserves exact model inputs and standalone v1/v2 reports after successful audit. Also accept plain Rust comparisons in v2 snapshots and complete induction reports with the original system in [v3 snapshots](docs/decisions/0066-state-history.md). Only `--include-state` permits state replay. Otherwise the snapshot is a gap. Compare state results only under identical system and original specification bytes and settings. Preserve both generated claims and the expanded specification identity. A system change cannot count as a fix. Only `--include-source` enables compiled history replay. Otherwise report a source entry as a gap. Compare source outcomes only under the same baseline function bytes, frontend, compiler and flags. Never compare across different target kinds. Never replace an existing label. Recheck each entry with caller-supplied budgets. Compare adjacent revisions only under identical requirements and settings. Never bridge gaps or incomplete results. Exit 0 on published or fully replayed evidence including historical violations, 2 on invalid, missing or incomplete work and 3 on infrastructure failures or contradictions. Caller labels and checksums do not authenticate provenance.

### Evidence across model revisions

Keep three identities distinct. A **claim** binds its reviewed ID, revision, typed guard and assertion, input domain, observations, semantics, assumptions and relevant calculation dependencies. An **attempt** adds the check purpose, encoder, exact solver input, backend version, settings, limits and evidence method. A **run** retains the original file identities, complete manifest, review metadata and policy decision. A run must identify the origin of any reused attempt.

[State impact](docs/decisions/0094-state-impact.md) freezes a common system and includes IND-BASE and IND-STEP on both sides. Report both original specification digests and the system digest alongside complete fresh impact results for the expanded manifests. Apply the 1 MiB limit to each input and each expansion. A successful diagnostic may report a regression. No release or proof reuse follows.

[Committed impact](docs/decisions/0098-git-impact.md) fixes the original model, specification and optional system at one trusted base. Read only the proposed model from the candidate. Record all four Git identities when a system is selected and keep the system field null otherwise. Reject changed specification selection in this mode. Apply the same fresh checks and diagnostic exit rules.

Validate the entire model first. Record feasibility and violation dependencies separately. Trace both branches, conversions, definedness and transitive definitions. Internal node indices are local to a compilation. Neither a matching requirement ID nor a matching SMT suffix establishes identical evidence. Use separate, versioned diagnostics so v1 reports retain their meaning.

### Agent workflow

[Agent diagnostics](docs/agents.md) default to JSON v1 with no release authority. Validate citations, nonempty assumptions and exactly one pair of complete, guard-active examples with opposite defined assertion values per draft ID. Reject copied approval. A separate critic reviews coverage, vacuity, boundaries and deviations from intent. Its judgment remains advisory. Recorded inputs are synthetic by default. ChatGPT access is opt-in, with 120 seconds and 64 KiB per response. Limit context and serialized advice input to 16 KiB. The critic also receives the proposal. Use two separate sessions for live drafting and critique, one for advice. Invalid recordings exit 2, provider failures exit 3.

An existing agent can use [session requests](docs/decisions/0036-agent-session.md) without a provider subprocess. Print one diagnostic v1 task and exit 2 when a response is absent. Derive the response basename from the role, prompt and exact inputs including the prior proposal when supplied. For a single rule, bind the reviewer task to exact text and locally validate the three suggestion arrays. Bind critique to the validated author's bytes. Bind advice to the current target outcome, witness and query budget. Validate all replies locally. With `--retain-ids`, require the new draft to include every previous ID. Additions are allowed. This preserves names only. Caller-supplied files cannot establish authorship or independent review.

[Session revision](docs/decisions/0062-draft-revision.md) requires an unapproved prior proposal validated against its original context. Include only its sorted IDs, exact scope and ordered typed inputs and outputs alongside the new author context. Reject dropped IDs and changed scope or interface before critique. Bind both tasks to the exact prior context as well as the other session inputs. Preserve v1 draft output and existing session behavior without the new flags.

[Draft comparison](docs/decisions/0061-draft-comparison.md) validates each unapproved raw v1 proposal against its own context before comparing the two typed manifests with the review engine. Require both contexts (16 KiB each) and both proposals (64 KiB each). Pair annotations by ID, expose changed assumptions, citations and examples and flag changes to context bytes. Preserve all changed, added and deleted claims, symbolic counterexamples and unresolved comparisons. In `draft_comparison` v1 exit 0 only for unchanged typed content and identical contexts, allowing claim and annotation reordering. Exit 2 for changes, invalid inputs or unresolved checks and 3 for file or tool failures. The nested review never retains approval. No provider or release authority.

Require named JSON records at every level of a provider reply and prior proposal. Keep list and expression arrays and documented default fields. Reject `--retain-ids` with any provider other than `--session` before reading context or invoking Codex.

The [direct client gate](docs/decisions/0105-subscription-events.md) requires one unambiguous ChatGPT login and explicit `--no-subagents` in addition to the existing feature disables. Reject a reported tool item, unknown stream shape, duplicate key, commentary-only answer, multiple threads or events after completion. Keep the existing session and recorded paths independent of client installation.

The [subscription adapter](docs/decisions/0029-codex-transport.md) preserves host proxy and certificate settings, never API keys or service overrides. Cap Codex event and diagnostic streams at 512 KiB each, reject incomplete or failed turns and report proxy denial without returning provider logs. An active network grant and a writable signed-in runtime are separate from local login status.

Use fresh model checks and retain every original outcome for [strategy diagnostics](docs/strategy.md). Require 2–16 cases, defined and exhaustive under the original guard, with feasible subgoals that keep the original assertion. A repair needs an approved required violation, replay of each counterexample and a fresh proof of every replacement claim against the same specification bytes. Restrict edits to one binding value. Exit 0 for a checked diagnostic, 1 for a required violation remaining in scope, 2 for invalid or incomplete work and 3 for execution failures or contradictory evidence. Accept `--timeout-ms` on all three solver-backed diagnostics. No provider can set a proof result.

[Case split consistency](docs/decisions/0099-split-consistency.md) requires both directions. Interpret original query assignments against every generated obligation and split assignments against every original claim. Use saved and fresh assignments on replay. Any concrete contradiction of a proof returns 3, including on an unrelated claim. Samples cannot establish proof or override an incomplete attempt.

[State strategy checks](docs/decisions/0091-state-strategy.md) on `check-split` and `check-repair` use the same expanded manifest as induction. Retain every original claim plus IND-BASE and IND-STEP with their original approval settings. Freeze those obligations across edits and allow splits of a generated claim. Bind the exact specification, system and expanded manifest digests on v2 reports and audits. Each input and the expanded manifest must fit 1 MiB. Existing strategy policy and nested model formats are unchanged.

For [model repairs](docs/decisions/0071-repair-consistency.md), challenge every proven replacement claim at every original violation input. [Check both models](docs/decisions/0100-repair-samples.md) against all observed feasibility and violation assignments, including fresh replay assignments. Interpret the same inputs using each model’s own outputs. A contradiction exits 3 even when the original ID is repaired at that input. Keep both full reports and individual diagnoses. Apply the same rule on strategy replay.

[State advice](docs/decisions/0092-state-advice.md) selects a target from the expanded specification and includes both generated obligations in the provider input and every original or replacement verification. Include the raw specification and system digests in session task identity. Emit v2 advice and replay reports bound to the same three state digests as local strategy checks. Preserve v1 pending requests and the 16 KiB data limit for prompts.

For [model advice](docs/decisions/0059-advisor-evidence.md), verify before reading the reply. In direct mode, [reject invalid targets and oversized requests](docs/decisions/0060-advice-input-errors.md) before login with exit 2. Authentication, transport and malformed direct replies exit 3. Once a baseline exists, preserve it on provider file errors with a diagnostic, null `advice` and `check`, and exit 3.

Rust advice requires a fresh conclusive comparison and an approved required target with a compiled violation. Allow an agent to select one existing candidate comparison by index and replace only its operator with another supported comparison. Keep emitted session prompts private. Direct provider transmission requires explicit selection. Send only the specification, candidate text, threshold list, target ID and compiled target witness as data. Bind session requests to both input functions, specification and query budget. Require unchanged baseline and requirements, a fresh full source comparison and compiled replay of the prior counterexamples. Preserve both reports. Replay every original violation if all replacement outcomes are proven or refuted with compiled confirmation, even when a required draft keeps the decision incomplete. Retain exit 2 in that case. Use exit 0 for a passing replacement, 1 for remaining approved required violations, 2 for invalid, pending or incomplete work and 3 for execution failure or contradiction. No automatic writes or release authority.

With [witness filtering](docs/decisions/0074-focused-advice.md), include per-site comparison outcomes and permitted operators derived only from the selected compiled violation. Preserve the original indices. Exclude skipped comparisons, unchanged truth values, oversized edits and changes that leave the target unsatisfied at this assignment. If no options remain, return 2 before session lookup or login. Reject out-of-list suggestions before verification. Every eligible proposal still requires complete source and witness checks. Keep the serialized prompt data within 16 KiB.

[Prepared interpretation](docs/decisions/0102-prepared-evaluation.md) may retain a compiled typed program within a batch of source observations. Validate every assignment separately in the original input order. Keep independent programs for each translation and preserve complete agreement with the one-shot evaluator. No solver or output reuse follows.

[Rust repair consistency](docs/decisions/0101-rust-repair-samples.md) interprets the union of observed inputs against both translated models and rejects any contradiction of a proof with exit 3. Include fresh and saved assignments during audit. Keep this distinct from the compiled replay of original violations.

[Rust advice replay](docs/decisions/0068-rust-advice-replay.md) requires the original inputs, ID, timeout and an independently supplied suggestion. Check the operator and byte location, both conclusive source reports and all compiled violation replays against the replacement. Accept reports up to 16 MiB. Preserve the saved result separately in `rust_advice_replay` v1. Exit 0 on consistent replay even for a failed edit or a conclusive replacement pending approval, 2 for invalid or incomplete evidence and 3 for file, tool or contradiction errors. No provider call or release authority.

[Model strategy replay](docs/decisions/0070-strategy-replay.md) requires a caller-selected plan, replacement or recorded advice and the original model, manifest and budget. Check both fresh v1 reports and reconstruct the complete split or repair diagnostic. For advice, require an identical original attempt inside and outside the strategy, plus a matching suggestion for the selected target. Limit reports to 16 MiB and keep existing input limits. The v1 diagnostics `strategy_replay` and `model_advice_replay` exit 0 for consistent conclusive evidence, 2 for invalid or incomplete work and 3 for execution failures or contradictions. Preserve saved outcomes independently. No provider call or release authority.

## 5. Roadmap

Follow the [staged product roadmap](docs/roadmap.md#proposed-delivery-stages). First [test the premise](docs/rulebook-experiment.md) on existing public revisions, counting skipped cases. The original proposal began with Rust. The [current development trial](benchmarks/rulebook/README.md) uses TypeScript and tests whether a short, complete account improves human decisions. The hosted rollout and later markets depend on that result. Numerical thresholds are proposals for review.

### Engine milestones

0. **Complete.** Replace the old workspace and workflows. See [the reset and migration](docs/milestone-0.md).
1. **Complete for models.** Prove all five claims, confirm the threshold violation on the faulty variant, replay witnesses, reject unsupported calculations and distinguish timeouts. Check agreement with compiled examples on boundaries and seeded inputs. Introduce opt-in Codex review.
2. **Implemented for models · Understand repeated changes.** Follow the [milestone 2 acceptance tests](docs/incremental-verification.md) in order. Keep draft assistance optional throughout.
   1. **Implemented.** Predict invalidation for every claim. Always run the full verifier on both models. On the threshold edit only FEE-03 is independent, four claims require fresh evidence and only FEE-01 fails.
   2. **Implemented.** Review specification changes. Show lost coverage or unresolved comparisons and require fresh approval for changed claims. Preserve independent critique of any proposed drafts.
   3. **Implemented.** Allow opt-in local reuse only for proven, identical obligations with validated evidence. Require per-claim agreement with forced fresh runs, including corruption and timeout cases.
3. **Implemented for restricted pairs.** Bind separate baseline and candidate Rust files to shared inputs, distinct namespaces and explicit observations. Specify the supported Rust subset and document lowering, evaluation order, panic, overflow and cast semantics before claiming support. Check the five fee requirements on good and faulty pairs. Replay source violations on compiled code. Include an equivalent rewrite, unsupported construct and a second domain such as class-specific resource scheduling.
4. **Implemented for single calls and acyclic call graphs.** [Composition](docs/decisions/0016-composition.md) checks contract validity and applicability before using the postcondition. Abstract failures leave the run incomplete unless `--refine` rechecks the actual callee with the unchanged caller requirements. Reprove changed callees. Retain caller evidence only where a checked, unchanged contract applies and preconditions hold. Recheck cycles together or mark them unsupported. Add budgeted backend routing only for a measured gap against Z3. Validate any suggested repair against the frozen requirements.
5. **Implemented for sequential transitions and one- and two-key refunds.** [State verification](docs/decisions/0017-induction.md) checks base and successor obligations for a supplied invariant. Keep history replay finite and diagnostic. The [refund fixture](examples/refunds/README.md) covers one payment, one durable idempotency key and serial atomic requests. Concurrent delivery, crash recovery, settlement services and ledgers are outside this example.

The [integration inventory](docs/roadmap.md#existing-engine-integration-and-acceptance-criteria) tracks Git, pull request, review, history and evaluation criteria. The engineering queue below records possible work, not a commitment to expand syntax before the trial.

The [development checks](docs/development.md) are the CI acceptance gate for milestones 0 and 1. Exercise the release binary against real Z3 and keep live agent calls out of CI.

### 5A · Two durable refund keys

The [two-key example](examples/ledger/README.md) uses a fixed settled payment, remaining balance, total credited, and a durable flag and amount for each of two keys. Begin with the full balance and no credits. Apply each event atomically. Credit exactly the requested amount on the first positive request within the remaining balance for that key. Leave all state unchanged on rejection or retry, including a conflicting amount. Preserve the other key. Require defined arithmetic and prove that cumulative credits equal both the sum of key amounts and the decrease in balance, including at the u64 boundary.

Check reset and preservation separately, require feasible business guards and compare histories with an independent implementation. Reproduce bad reset, duplicate credit, wrong selection, cross-key interference, aggregate excess, rejection consuming a key and arithmetic overflow from reset. Keep approval independent of proof outcomes.

### 5B · Settlement delivery

The [settlement fixture](examples/settlement/README.md) models one expected payment. Start unfunded. Only a first matching positive settlement may make funds available. Ignore duplicates, including conflicts. Ignore premature refund requests without consuming keys or scheduling work. A later delivery is a fresh attempt. Once funded, apply the two-key policy. Test both order-sensitive histories and harmless reorderings, delays, conflicting data, the u64 boundary and duplicate settlement after spending. Prove reset, induction, definedness, funding, movement, the shared cap and all rejection paths.

### 5C · Recovery across a lost acknowledgement

The [recovery fixture](examples/recovery/README.md) separates durable intent and completion from a volatile acknowledgement and a provider's durable record. Require a positive amount and stable key, one payment on the first send, no movement on replay, explicit completion only after acknowledgement and preservation of durable state across crashes. Check a retry with and without provider deduplication, a lost intent and a premature completion. Reproduce failures from reset. State delivery and atomicity assumptions explicitly. No liveness claim follows from these safety checks.

### 5D · Bounded histories

Enumerate words over explicit event assignments at fixed constants, in increasing length and input order. Start with reset. Return a replayable, shortest observed failure within the supplied alphabet. Report incomplete execution separately. Reject oversized searches before enumeration. Validate even unvisited event assignments. No bounded result may authorize release or discharge an induction obligation. Test a refuted induction step unreachable from reset, a reachable retry, malformed inputs and exhausted bounds.

Compile the transition and invariant once per search and validate the complete alphabet before exploring any word. Each word has reset semantics. Within a search, [retain the exact common prefix](docs/decisions/0077-search-prefixes.md) of the previous clean history and recompute every divergent step. Apply every byte and observation limit to the full word. Preserve history identity, shortest witnesses, invalid inputs and incomplete outcomes with the [differential benchmark](docs/state-search-cost.md). Search limits remain unchanged.

[Trace comparison](docs/decisions/0093-trace-comparison.md) runs one history on two models under a fixed specification and system. Record each first failure and first output difference, including reset at event zero. A stopped execution or unresolved guard or invariant makes the comparison incomplete. Retain both traces and restrict comparisons to observed events. Exit 0 on completion regardless of observed failures, 2 on invalid or incomplete work and 3 on file errors. No proof or release authority.

[Trace reduction](docs/decisions/0078-trace-reduction.md) preserves the complete input history’s trace and independently replays the shortest ordered subsequence of observed transitions to the same first failure with identical retained pre-states and events. Reject reductions of incomplete histories, including unresolved later steps. Never use a reduced history as a substitute for original cumulative effects or as proof.

### 5E · Shared reservations

The [two-key fixture](examples/reservations/README.md) reserves settled funds before payment. Model one atomic delivery at a time. Preserve both commitments and provider receipts across crashes, clear only volatile acknowledgements and assume atomic provider deduplication. Require all 12 claims plus reset and step induction. Reproduce overbooking, a lost reservation and duplicate payment from reset. Compare every step with an independent journal at zero, exact capacity and maximum amounts. No concurrency or liveness guarantee.

### 5F · Interleaved refund attempts

The [two-worker model](examples/interleaving/README.md) represents concurrent attempts as interleaved atomic reads and commits. A read stages an eligible request without reserving funds. Every commit consumes its own slot. Issue and record a credit atomically only if the staged key is still free and current funds suffice. Check INT-01 through INT-08, reset and preservation. Compare both commit orders with an independent ledger. Require reachable same-key and different-key stale-read failures from reset, including a duplicate that fits the payment cap. No assumption about scheduling fairness or external services follows.

### 5G · Dispatch and delayed delivery

The [delivery model](examples/delivery/README.md) has one stable key and one settled payment. Persist the first affordable positive amount. Preserve one coalescing transport slot through local crashes. Delivery, response and local completion are separate atomic events. Require a matching reply after a durable receipt, preserve the original amount across conflicting retries and prohibit any duplicate credit even after completion. Prove DLV-01 through DLV-09 and both induction obligations. Reproduce payload redirection, acceptance of an incorrect acknowledgement and a late duplicate payout from reset. Assume atomic provider deduplication. No eventual delivery claim.

### 5H · Two in-flight keys

The [two-slot fixture](examples/inflight/README.md) checks two reservations on one settled payment. Queue atomically with reservation. Match authenticated replies by key and amount, consume only the selected message and preserve both slots through local crashes. Require FLT-01 through FLT-13 and both induction obligations. Reproduce wrong-key acknowledgement, cross-key delivery, a late second credit and excess commitments from reset. Keep atomic provider issuance and durable per-key receipts explicit. No claim about liveness or unbounded transport.

### 5I · A transfer without a local receipt

The [separate receipt fixture](examples/provider-gap/README.md) distinguishes the external transfer from a local durable receipt. Keep the same fixed amount and operation key across crashes. Check GAP-01 through GAP-08 and both induction obligations under exclusive execution, final posting lookup and no late settlement. Reproduce missing and duplicate payment from reset when the worker ignores external status. Require identical local restart fields in the two histories. No provider deduplication or liveness assumption.

### 5J · Settlement after a timeout

The [late settlement example](examples/late-settlement/README.md) checks one refund with a primary and one distinct retry. Preserve uncertainty after timeout. Require final primary decline before admitting a retry. Prove LATE-01 through LATE-11 and both induction obligations. Reproduce overlapping commitments before either settlement and a missed retry after an authoritative decline. Assume each attempt has one irreversible terminal outcome. No cross-attempt deduplication or progress guarantee.

### 5K · Outstanding retries and receipt retirement

The [receipt retirement model](examples/receipt-retirement/README.md) counts all pending copies for one fixed refund key without coalescing. Require sender closure and an empty queue before discarding a receipt. Prove RET-01 through RET-09 and both induction checks. Reproduce the first unsafe cleanup and subsequent duplicate payment independently for a pending copy and a later send. Assume atomic events, an exact count, no hidden retries and no key reuse. Keep the permanent issuance journal separate from all operational decisions.

The [offline refund review](docs/refund-review.md) must preserve the same committed policy throughout, identify both affected claims, audit the one-binding repair, reproduce the exact credits on two complete histories and report both resolutions after fresh archive replay. Use the supplied replacement throughout. No provider or publication is required.

### 4B · Multiple unconditional calls

Accept a typed acyclic graph of named model calls. Require deterministic dependency order and report every transitive dependency. Prove each implementation independently and every concrete call site's preconditions over all top-level inputs. Only then check the caller for every joint result allowed by the contracts. Preserve blocked claims, retain abstract failures as incomplete unless refined with the actual computations, and reject cycles, shadowing and ill-typed wiring. Exercise shared dependencies in a split-payment example.

### 4C · Incremental graph verification

The [graph regression suite](examples/graph/README.md#reuse-across-revisions) checks the following contract. Bind each abstract caller proof to all typed contracts and wiring in deterministic order. Permit reuse across a safe implementation rewrite only after every prerequisite passes afresh. A changed contract, typed interface or source edge must invalidate dependent caller evidence. Compare outcomes by requirement against forced fresh checks for diamonds, transitive chains, multiple callers and refinement. Never allow a warm caller to mask a broken implementation.

With [`graph --share-callees`](docs/decisions/0065-shared-callees.md), reprove each distinct implementation obligation afresh in this invocation. Share only an earlier passing result for identical generated specification and implementation bytes. Always reprove every site precondition. Carry the complete reports and a `callee_origins` map from copy to original site in `call_graph` v2. Reject `--fresh` with sharing. Keep v1 and independent prerequisite execution as the default. Retain existing caller proof identities, cache behavior and refinement policy.

### Multiple call dependency discovery

Bind explicit v1 wiring to typed module contracts by ID, revision and contract digest. Resolve only caller-selected files. Require all modules to be used, reject duplicate identities and stale or missing references and validate the assembled graph before returning it. Limit the graph to 1–16 modules and 1–16 calls, 1 MiB per input and 1 MiB for the assembled graph. Identity mode only extracts the contract ID, revision and digest. Assembly validates the graph without proving claims. File renames preserve logical identities. Implementation edits under a pinned contract still require fresh checks.

[Discover direct edges](docs/decisions/0032-discovery.md) from validated typed calls. Track additions, removals, changes to complete calls and downstream effects. Report extra and missing edges and affected sites against optional labels. Challenge predicted unchanged sites against fresh checks. Recheck the caller when prerequisites permit. Exit 0 on complete diagnostics including a correctly identified failure, 2 for invalid or unresolved selections, 3 for tool failures or missed regressions. No release authority.

[Committed module discovery](docs/decisions/0063-git-modules.md) uses exact local Git selections and one base wiring file for both revisions. Require 1–16 explicit module paths per side. Default to the same paths unless a full candidate list is supplied. Bind each file to commit, path, blob and digest, and each module to its typed contract. Require both assemblies to succeed before running fresh dependency discovery. Preserve its exit codes, including 0 on a completed diagnostic with a failing candidate. Missing selections or stale contracts exit 2 without a partial graph. Git tool and blob size failures exit 3. No release authority or coverage of candidate wiring edits.

[Rust call inspection](docs/decisions/0082-rust-call-wiring.md) checks one complete caller with 1–16 Boolean or u64 parameters, 1–16 direct calls to named graph helpers and one directly returned call result. Check positional arguments against graph signatures and compare actual order, bound site names, helper identities and returned result. A direct tail call uses the graph's unique return site name and marks it as inferred. Never execute the caller, infer external definitions, certify correspondence or skip graph checks based on inspection.

[Committed caller inspection](docs/decisions/0083-committed-callers.md) binds both Rust callers to the already resolved Git objects and corresponding assembled graphs. Preserve both fresh model checks when source inspection fails. Require explicit rename selection. In `git_dependency_discovery` v2 an unavailable, unsupported or differing caller yields exit 2, and a tool error yields 3. Keep the full-check flag true and grant no release authority. V1 remains the default.

[Helper correspondence](docs/decisions/0084-rust-helper.md) checks the original implementation contract and a separate unapproved equality against a selected restricted Rust function with the exact contract name. Use the same guard for both. Require full graph validation, fresh verification, and compiled confirmation of feasibility and violation samples. Exit 0 for two proofs with an approved contract and matching compiled observations, 1 for conclusive refutations under an approved contract, 2 for invalid, unsupported, unapproved or inconclusive cases, 3 for execution or translation failures. No release authority, caller proof or implicit source selection.

[Helper replay](docs/decisions/0085-helper-replay.md) requires the original graph bytes, site, Rust bytes and timeout. Validate the v1 envelope (16 MiB maximum), regenerate both claims, audit each solver query and replay all recorded assignments against the interpreter and a fresh harness with matching compiler identity. The v1 replay exits 0 on successful reproduction, including a saved refutation or pending approval, 2 for invalid or incomplete evidence and 3 for execution errors or fresh disagreement. It has no release authority.

[Combined source checks](docs/decisions/0087-graph-sources.md) require a single direct result, explicit caller and exactly one source per contract ID. Keep every fresh implementation and precondition check, refine abstract failures, compare caller wiring without execution and check each distinct helper under its formal precondition at the first lexical site. List every covered site. Exit 3 on execution errors or contradictory implementation outcomes, then 1 on graph or helper failure, 2 on incomplete checks, invalid selection or wiring mismatch, 0 only on complete agreement. The v1 report has no release authority. No implicit module resolution.

[Combined replay](docs/decisions/0088-graph-sources-replay.md) validates a complete v1 source check up to 16 MiB against independently supplied inputs. Rebuild the entire caller inspection, site inventory and aggregate outcome. Replay the fresh graph with refinement and all distinct helper checks. Emit a v1 diagnostic with the saved exit only on successful reproduction (exit 0), including reproduced failures or wiring mismatches. Invalid or incomplete evidence returns 2. File or execution errors and fresh contradictions return 3. No release authority.

[Committed source checks](docs/decisions/0089-committed-graph-sources.md) use only the selected base graph and the selected candidate's caller and helper blobs. Use literal repository-relative paths and explicit rename selection. Bind each resolved commit, path, blob and digest in v2 check and replay records. Require the same identities and source mode before solver access. No fallback to local paths. Invalid selectors or missing objects return 2, tool errors return 3. Local v1 is unchanged.

### Financial evaluation

The [frozen financial corpus](docs/financial-evaluation.md) v1 includes six default cases and four separately selected shared-reservation cases. Preserve case denominators and explicit unresolved results. Reject any accepted known fault, missing result or discrepancy with forced fresh verification. The public holdout measures a separate workload.

[Finance v2](docs/finance-v2.md) is opt-in. Preserve all ten v1 cases and add 17 cases across five more state families. Check a pinned history from reset for every state case, including the first failing event and exact retained observations after reduction. Report proof and history counts separately. The expanded selection includes 27 cases, 18 known faults, 318 distinct case and claim pairs and 25 state histories. Keep v1 as the default.

### Local proof store coordination

Serialize each read, publication, eviction and quarantine operation across cooperating Unix processes in a dedicated private directory. Hold no store lock during solver work. A forced contradiction against a validated entry must retain both origins, durably block reuse and republishing of that key, and surface an infrastructure error. Reject stale writes after quarantine even if the prior file has been evicted. Bound committed proof data to 64 MiB and 4,096 entries. Preserve quarantine records, unrelated files and prior complete evidence across interrupted replacements. The [benchmark](docs/cache-benchmark.md) compares six edit scenarios with forced verification on three 4,096-node graph shapes. The [impact diagnostic benchmark](docs/cache-benchmark.md#impact-explanation-repeatability) compares complete paths, reasons and actions across repeated fresh checks of output, shared-root and revision edits. Solver execution remains serial. Reconcile [concurrent cold results](docs/decisions/0046-cold-conflicts.md) against the latest intact entry before publication. Store non-reusable observations of an infeasible guard or violation alongside proof entries within the same capacity limits. A validated contradiction must preserve both origins in quarantine and return exit 3. Coordination excludes uncooperative or outdated clients, separate stores and evidence lost before either process observes the other. No locking or eviction guarantee applies on non-Unix targets.

[Exercise simultaneous writers](docs/cache-benchmark.md#competing-publications) at both limits. Check exact victims, quarantined keys, surviving proof contents, per-claim provenance and agreement with fresh solver runs. For independent stores compare outcomes and obligation identities without transferring entries. A run may reuse different writers for different claims.

### Engineering queue

Keep follow-ups here until each has a reproducible acceptance test. Limit changes to one independently verified checkpoint at a time.

- **Stateful systems.** The combined example assumes atomic reservation. The two-worker fixture checks overlapping attempts with atomic commits. The single-key delivery example now separates provider issuance from local confirmation. The two-key fixture admits distinct in-flight messages, one per key. The separate receipt example assumes a final lookup and one exclusive worker. The late settlement fixture allows one distinct retry after final decline. The retirement fixture counts multiple queued copies under one key with an authoritative snapshot. Hidden copies, distributed cleanup and revocable settlement remain open. Before increasing search limits, measure peak memory and latency on the enlarged workloads. Require explicit event assumptions and a reproducible trace for each reachable failure.
- **Composition.** The [graph benchmark](docs/graph-benchmark.md) measures all concrete predecessor costs and compares within-run implementation sharing against ordinary and forced runs. Require measurable savings before adopting finer-grained reuse. Require per-claim agreement with forced fresh checks across the graph suite. Require a measured coverage or cost gap before adding a backend. Proposed repairs must pass the original frozen requirements.
- **Rust coverage.** The [differential suite](docs/decisions/0050-branch-coverage.md) checks localized branch edits and unsafe forms. Require differential checks against compiled behavior, including truncating casts, eager failures and short-circuiting, before admitting new forms.
- **Impact scaling.** The [serial impact profile](docs/cache-benchmark.md#process-tree-memory-and-tail-latency) samples process-tree RSS and measures p95 latency. Repeat on dedicated hardware with an explicit memory budget before adding parallel execution. Require stable explanations, unchanged outcomes and a measured improvement within the agreed memory budget.
- **Cache investigations.** Before sharing evidence across machines, define authenticated origins, per-key reconciliation and quarantine propagation. The local benchmark compares independent runs and leaves every store isolated.
- **Agent integration.** Separate Codex author and critic requests have completed on the synthetic fee example using an existing subscription session without API credentials. Direct client transport still needs confirmation on a compatible signed-in runtime. In-session rule review, drafting, critique, proof splitting, model and induction repair and Rust comparison repair have exercised the session interface with synthetic inputs. The session option binds tasks to inputs and can retain draft IDs. Existing raw recordings remain unbound. Use draft comparison for changed semantics even when IDs match. An independent reviewer must assess the intent.
- **Repository discovery.** Explicit module assembly and Git comparisons cover renamed, missing and shared modules under fixed wiring. A selected straight-line Rust caller can be compared to explicit typed edges. A selected restricted helper can be compared with its modeled body. The combined diagnostic requires explicit coverage of every declared contract. Cross-file resolution and complete coverage of arbitrary implementations remain open.
- **Approval history.** Signed records still depend on a protected policy. A hosted installation must establish independent role owners, current revision distribution, key rotation and rollback protection before relying on that policy.

## 6. Change control

Reconcile every change with this file and the [decision register](docs/README.md). Preserve the distinction between shipped contracts, trusted assumptions and queued work.

| Decision | Scope |
| --- | --- |
| [0008](docs/decisions/0008-finance.md) | Reset the workspace and retire legacy compatibility. |
| [0009](docs/decisions/0009-model-evidence.md) | Establish typed models and report v1. |
| [0010](docs/decisions/0010-cli-and-review.md) | Separate verification, concrete evaluation and Codex review. |
| [0011](docs/decisions/0011-parallax.md) | Adopt Parallax and prioritize repeated verification across revisions. |
| [0012](docs/decisions/0012-impact.md) | Compare dependencies against two fresh runs. |
| [0013](docs/decisions/0013-review.md) | Check changes against a trusted manifest. |
| [0014](docs/decisions/0014-local-reuse.md) | Isolate proof queries for local reuse with report v2. |
| [0015](docs/decisions/0015-restricted-rust.md) | Compare independent restricted Rust functions. |
| [0016](docs/decisions/0016-composition.md) | Check a single call and refine abstract failures. |
| [0017](docs/decisions/0017-induction.md) | Generate induction obligations and simulate finite histories. |
| [0018](docs/decisions/0018-delegated-review.md) | Permit independent agents to approve requirements. |
| [0019](docs/decisions/0019-ledger.md) | Check a shared refund limit across two durable keys. |
| [0020](docs/decisions/0020-settlement.md) | Check settlement notifications and refund ordering. |
| [0021](docs/decisions/0021-recovery.md) | Separate durable provider receipts from volatile acknowledgements. |
| [0022](docs/decisions/0022-bounded-search.md) | Enumerate finite histories and reproduce shortest failures. |
| [0023](docs/decisions/0023-call-graphs.md) | Verify acyclic graphs of named calls against joint contracts. |
| [0024](docs/decisions/0024-branch-returns.md) | Check nested conditional returns and direct comparisons in Rust. |
| [0025](docs/decisions/0025-evidence-replay.md) | Validate and rerun saved model queries without trusting report commands. |
| [0026](docs/decisions/0026-store-coordination.md) | Coordinate Unix proof storage, eviction and quarantine. |
| [0027](docs/decisions/0027-agent-workflow.md) | Check structured drafts, splits and proposed single-binding repairs. |
| [0028](docs/decisions/0028-approval-records.md) | Pin independent review to exact manifest and model bytes. |
| [0029](docs/decisions/0029-codex-transport.md) | Preserve proxy settings and handle subscription failures. |
| [0030](docs/decisions/0030-git-revisions.md) | Read exact committed Rust sources under the base policy. |
| [0031](docs/decisions/0031-reservations.md) | Check competing commitments and dispatch across crashes. |
| [0032](docs/decisions/0032-discovery.md) | Check dependency predictions against fresh graph verification. |
| [0033](docs/decisions/0033-ci.md) | Produce CI summaries and candidate annotations locally. |
| [0034](docs/decisions/0034-history.md) | Audit local evidence history and classify comparable revisions. |
| [0035](docs/decisions/0035-finance-corpus.md) | Freeze synthetic regression and evaluation workloads. |
| [0036](docs/decisions/0036-agent-session.md) | Check responses from existing agent sessions and retain draft IDs. |
| [0037](docs/decisions/0037-interleaving.md) | Check conflicting refund reads with atomic commits. |
| [0038](docs/decisions/0038-source-replay.md) | Rebuild source evidence and replay compiled samples. |
| [0039](docs/decisions/0039-composition-replay.md) | Audit a single-call contract and refinement. |
| [0040](docs/decisions/0040-graph-benchmark.md) | Measure prerequisite checks separately from downstream reuse. |
| [0041](docs/decisions/0041-expression-spans.md) | Locate source expressions and their enclosing branches. |
| [0042](docs/decisions/0042-graph-replay.md) | Replay every site and the caller from a typed graph. |
| [0043](docs/decisions/0043-source-history.md) | Archive Rust pairs and explicitly enable compiled replay. |
| [0044](docs/decisions/0044-search-compilation.md) | Share compiled programs within a bounded search. |
| [0045](docs/decisions/0045-graph-assembly.md) | Resolve typed dependencies across explicit module files. |
| [0046](docs/decisions/0046-cold-conflicts.md) | Reconcile competing solver results before cache publication. |
| [0047](docs/decisions/0047-git-audit.md) | Reconstruct protected Git inputs and CI output. |
| [0048](docs/decisions/0048-review-session.md) | Review prose rules in an existing agent session. |
| [0049](docs/decisions/0049-delivery.md) | Check conflicting retries and delayed replies through crashes. |
| [0050](docs/decisions/0050-branch-coverage.md) | Compare guarded return paths with compiled Rust. |
| [0051](docs/decisions/0051-impact-memory.md) | Measure sampled process-tree memory and tail latency. |
| [0052](docs/decisions/0052-signed-approval.md) | Bind a detached signature to the protected policy and review. |
| [0053](docs/decisions/0053-reviewed-replay.md) | Recheck retained baseline reviews and model approvals before auditing saved verification. |
| [0054](docs/decisions/0054-input-modes.md) | Reject incompatible draft and archive flags and positional agent records. |
| [0055](docs/decisions/0055-publication-pressure.md) | Measure eviction and identify each reused proof under competing writers. |
| [0056](docs/decisions/0056-state-replay.md) | Rebuild induction obligations and replay all original and generated claims. |
| [0057](docs/decisions/0057-rust-guards.md) | Verify additional unsigned comparisons and lazy Rust guards with historical replay. |
| [0058](docs/decisions/0058-rust-advice.md) | Check agent-proposed source comparisons against compiled failures and frozen requirements. |
| [0059](docs/decisions/0059-advisor-evidence.md) | Retain model results on provider file errors and replay compiled witnesses despite pending approval. |
| [0060](docs/decisions/0060-advice-input-errors.md) | Return exit 2 for invalid model advice requests before Codex login. |
| [0061](docs/decisions/0061-draft-comparison.md) | Check successive unapproved proposals for changed semantics, assumptions and examples. |
| [0062](docs/decisions/0062-draft-revision.md) | Keep the observation interface fixed across session revisions. |
| [0063](docs/decisions/0063-git-modules.md) | Compare committed module implementations under protected base wiring. |
| [0064](docs/decisions/0064-inflight.md) | Check two in-flight keys with independent reply identities and shared commitments. |
| [0065](docs/decisions/0065-shared-callees.md) | Share passing implementation proofs within one graph while rechecking every concrete site. |
| [0066](docs/decisions/0066-state-history.md) | Distinguish induction fixes from changes to the supplied system. |
| [0067](docs/decisions/0067-chained-guards.md) | Verify bounded homogeneous chains of lazy Rust guard terms. |
| [0068](docs/decisions/0068-rust-advice-replay.md) | Audit a recorded Rust operator edit and all original counterexamples. |
| [0069](docs/decisions/0069-cross-claim.md) | Check each proof against all assignments in the same model report. |
| [0070](docs/decisions/0070-strategy-replay.md) | Audit complete case splits, model repairs and recorded advice. |
| [0071](docs/decisions/0071-repair-consistency.md) | Challenge replacement proofs at counterexamples from other claims. |
| [0072](docs/decisions/0072-git-policy.md) | Compare committed requirements without changing the protected source policy. |
| [0073](docs/decisions/0073-inspection-inputs.md) | Trace source comparisons at one concrete input. |
| [0074](docs/decisions/0074-focused-advice.md) | Limit Rust advice requests to options that can resolve one compiled violation. |
| [0075](docs/decisions/0075-fee-review.md) | Exercise the protected fee review from a lost boundary through the corrected file. |
| [0076](docs/decisions/0076-provider-gap.md) | Reconcile external credits across a crash before a separate receipt write. |
| [0077](docs/decisions/0077-search-prefixes.md) | Reuse exact common prefixes in bounded search without changing enumeration. |
| [0078](docs/decisions/0078-trace-reduction.md) | Shorten a failing history and replay every retained observation from reset. |
| [0079](docs/decisions/0079-late-settlement.md) | Keep timed-out transfers pending until a final outcome. |
| [0080](docs/decisions/0080-finance-reachability.md) | Pair financial induction cases with reachable failures and trace checks. |
| [0081](docs/decisions/0081-policy-replay.md) | Reproduce saved local and committed policy reviews. |
| [0082](docs/decisions/0082-rust-call-wiring.md) | Compare straight-line Rust call sites with an independently supplied graph. |
| [0083](docs/decisions/0083-committed-callers.md) | Bind Rust caller wiring inspections to exact Git module comparisons. |
| [0084](docs/decisions/0084-rust-helper.md) | Check restricted Rust against one modeled helper under its original precondition. |
| [0085](docs/decisions/0085-helper-replay.md) | Audit saved helper diagnostics against regenerated claims and compiled results. |
| [0086](docs/decisions/0086-helper-methods.md) | Admit total ceiling division and saturating addition in standalone helpers. |
| [0087](docs/decisions/0087-graph-sources.md) | Check an explicit set of Rust sources against the complete modeled graph. |
| [0088](docs/decisions/0088-graph-sources-replay.md) | Replay caller inspection, the complete graph and every supplied Rust helper together. |
| [0089](docs/decisions/0089-committed-graph-sources.md) | Pin source selection and replay to the base graph and the candidate Rust blobs. |
| [0090](docs/decisions/0090-receipt-retirement.md) | Require sender closure and queue drainage before retiring a refund receipt. |
| [0091](docs/decisions/0091-state-strategy.md) | Include both generated induction claims in repair, split and replay checks. |
| [0092](docs/decisions/0092-state-advice.md) | Bind a model advisor to the original state guarantees and generated obligations. |
| [0093](docs/decisions/0093-trace-comparison.md) | Compare two transitions over one full history with independent resets. |
| [0094](docs/decisions/0094-state-impact.md) | Explain expired induction evidence under a fixed system and validate every prediction. |
| [0095](docs/decisions/0095-state-cache.md) | Bind isolated proof reuse and replay to the exact state system. |
| [0096](docs/decisions/0096-state-review.md) | Review state and event roles as well as generated reset and transition claims. |
| [0097](docs/decisions/0097-reviewed-induction.md) | Block induction until the complete trusted policy retains approval. |
| [0098](docs/decisions/0098-git-impact.md) | Compare committed models under the approved base specification and optional system. |
| [0099](docs/decisions/0099-split-consistency.md) | Reject split proofs contradicted by assignments from the other verification stage. |
| [0100](docs/decisions/0100-repair-samples.md) | Check repair evidence in both directions on every observed assignment. |
| [0101](docs/decisions/0101-rust-repair-samples.md) | Challenge edited Rust proofs at every saved and newly observed input. |
| [0102](docs/decisions/0102-prepared-evaluation.md) | Prepare each translated model once per concrete evaluation batch. |
| [0103](docs/decisions/0103-committed-state-review.md) | Review the complete specification and system at both committed revisions. |
| [0104](docs/decisions/0104-refund-review.md) | Reproduce the duplicate refund, verify the actual repair and replay its history. |
| [0105](docs/decisions/0105-subscription-events.md) | Require unambiguous subscription status and one text-only direct Codex turn. |
| [0106](docs/decisions/0106-rust-input-diagnostics.md) | Explain unsupported Rust items and signatures without changing the grammar. |
| [0107](docs/decisions/0107-module-identity.md) | Translate a reviewed Rust module with an opaque signed wrapper and explicit success tags. |
| [0108](docs/decisions/0108-amount-specialization.md) | Specialize seven published conversions with exact payloads and round trips. |
| [0109](docs/decisions/0109-percentage-examples.md) | Translate the published percentage constructors with explicit success and error outcomes. |
| [0110](docs/decisions/0110-percentage-rule.md) | Prove the percentage decision and result over all post-parse summaries. |
| [0111](docs/decisions/0111-module-replay.md) | Rebuild source selection, observations and solver evidence for a complete module audit. |
| [0112](docs/decisions/0112-percentage-json.md) | Compose normalized single-entry JSON field selection with percentage validation. |
| [0113](docs/decisions/0113-fallible-rust.md) | Compare typed Result methods across signed and unsigned revisions with compiled observations. |
| [0114](docs/decisions/0114-fallible-revisions.md) | Bind fallible methods to the base policy across committed renames. |
| [0115](docs/decisions/0115-fallible-helpers.md) | Bind private method calls and argument order to both revisions. |
| [0116](docs/decisions/0116-custom-errors.md) | Distinguish explicit fieldless errors in model and native replay. |
| [0117](docs/decisions/0117-external-trait.md) | Compile a separately checked signature and bind both implementations to it. |
| [0118](docs/decisions/0118-repository-checks.md) | Run a protected check list and audit every selected Git comparison. |
| [0119](docs/decisions/0119-init-check.md) | Draft unapproved equivalence policies and validate the complete source grammar. |
| [0120](docs/decisions/0120-repository-graphs.md) | Bind reviewed graphs and their complete candidate helper inventory to repository checks. |
| [0121](docs/decisions/0121-living-rulebook.md) | Make reviewed behavior the durable product and test the quality of the change list first. |
| [0122](docs/decisions/0122-typescript-playground.md) | Compare finite TypeScript behavior in a separate web application. |
| [0123](docs/decisions/0123-review-workspace.md) | Check versioned repository decisions and retain history. |
| [0124](docs/decisions/0124-language-adapters.md) | Separate model proofs, replayed examples and unverified operations. |
| [0125](docs/decisions/0125-scenario-replay.md) | Separate shared execution reach from distinct observations and rule decisions. |
| [0126](docs/decisions/0126-current-behavior.md) | Make the map, evidence-backed questions and independent rules available before a pull request. |
| [0127](docs/decisions/0127-snapshot-health.md) | Compare the rulebook with the mapped revision and distinguish reviewed samples from passing checks. |
| [0128](docs/decisions/0128-partial-observations.md) | Keep common representable examples and report the remainder explicitly. |
| [0129](docs/decisions/0129-answers-and-rules.md) | Connect a behavior question to applicable active rules and show contradictions. |
| [0130](docs/decisions/0130-codex-stop.md) | Run an optional local preflight on the Codex Stop event. |
| [0131](docs/decisions/0131-typed-calls.md) | Use bounded, traced receiver and record examples while retaining unresolved inputs. |
| [0132](docs/decisions/0132-numeric-limits.md) | Distinguish tested inputs and lower or upper bounds on an isolated integer declaration. |
| [0133](docs/decisions/0133-literal-inputs.md) | Replay documented literal argument trees with exact scenario identity and bounded record observations. |
| [0134](docs/decisions/0134-boundary-inputs.md) | Check adjacent rounding values, imported records, anonymous defaults and exact BigInt arguments. |
| [0135](docs/decisions/0135-large-maps.md) | Read selected public files at an immutable GitHub revision when an archive exceeds the bounded download. |
| [0136](docs/decisions/0136-test-setups.md) | Run a bounded setup and require the exact selected operation and assertion result on each revision. |
| [0137](docs/decisions/0137-native-cases.md) | Replay a reviewed package pack in an isolated owner-selected container with no release authority. |
| [0138](docs/decisions/0138-test-discovery.md) | Check a bounded set of further source files from a pinned map and retain active rule scenarios through refresh. |
| [0139](docs/decisions/0139-first-use.md) | Rank observed behavior, separate source clues from results and replay a chosen input against a pinned module before accepting its rule. |
| [0140](docs/decisions/0140-assumptions.md) | Recheck fully specified calculations, ask for missing inputs and mark simulated decisions separately from live application behavior. |
| [0141](docs/decisions/0141-personal-planner.md) | Require explicit review and isolated execution of agent-proposed calls and retain the exact mapping in version 5 rules. |
| [0142](docs/decisions/0142-loan-demo.md) | Check a saved loan quote against a reversible edit in a private walkthrough with a version 5 export. |
| [0143](docs/decisions/0143-workspace.md) | Separate browsing, questions and public repository entry in the web workspace. |
