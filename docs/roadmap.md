# Product integration

These criteria track delivered capabilities and proposed work. Keep the [current CLI and evidence contracts](../SPEC.md#2-current-implementation) as the reference. Start with local fixtures and saved reports. Defer hosted storage and a web interface until the workflow below is reproducible.

The [offline fee review](fee-review.md) exercises the local workflow from policy review through history replay in one command. It uses a recorded suggestion and separate committed paths at one revision.

The [refund review](refund-review.md) exercises the stateful path from pinned policies and impact through a recorded repair, full payment histories and independent replay.

## 1. Compare Git revisions locally

[Implemented for one restricted Rust pair](revisions.md). Resolve the selected base and candidate to commit IDs. Record both paths, blob IDs, content digests and the protected specification revision. Test an unchanged file, an equivalent rewrite, the [fee threshold regression](fees.md), a rename, a deletion and a missing commit. Require identical per-claim outcomes to a direct comparison of the same bytes. Report unresolved inputs explicitly. Leave a dirty checkout unchanged.

[Fallible methods](fallible-rust.md#compare-commits-under-the-base-policy) use the same base-owned Git selection with a separate compiled comparison and audit.

[Repository checks](repository.md) run the base-owned list in full and report uncovered changed Rust paths and changed controls. This is explicit coverage. Inferring dependencies for arbitrary Rust remains open.

## 2. Discover dependencies and review requirement changes

[Implemented for explicit, typed graph files](../examples/graph/README.md#discover-affected-calls). Use [assembly](assembly.md) to resolve explicit modules across files. [Git module discovery](assembly.md#compare-committed-modules) checks explicit module paths and renames against one protected caller. [Rust caller inspection](rust-calls.md) compares ordered calls from one selected straight-line function with the explicit graph. [Paired caller checks](rust-calls.md#check-both-callers-from-git) use the same committed objects as module discovery. A [single-helper check](rust-helper.md) compares a selected restricted function to its modeled result under the approved precondition. [Combined source checks](graph-sources.md) require all helper definitions and the caller against one graph. [Git selection](graph-sources.md#check-a-candidate-commit-under-a-protected-graph) fixes that graph at the base and reads all Rust files from the candidate. [Repository graph checks](repository.md#include-a-caller-with-several-helpers) include all selected helpers in change accounting and replay. Repository-wide inference from arbitrary Rust remains open. Compare discovered dependencies with hand-labeled chains, diamonds and disconnected components. Account for every expected changed dependency and report extra edges. Unknown edges must trigger broader checking. Compare every selected run with a fresh full run and block adoption on any missed regression.

[Review committed state policies](state-review.md#compare-state-policies-from-git) to check the invariant, event roles and ordinary requirements at both revisions.

Use [committed policy comparison](revisions.md#review-committed-requirements-separately) to inspect the same commits as the source check. Use [baseline review](incremental-verification.md#2-review-the-requirements-themselves) and [exact model records](decisions/0028-approval-records.md). Show added, removed and changed claims separately from code edits. Exercise changes to guards, assertions, assumptions, scope, domains, observations, definitions and source identity individually. Each must invalidate stale approval. Reject copied flags and self-review. Retain the [independent review](decisions/0018-delegated-review.md), rationale and exact reviewed inputs.

[Draft comparison](agents.md#compare-two-drafts) checks two proposals against their own contexts and reports lost coverage even when both retain the same IDs and include valid examples. An independent reviewer still needs to check the intent of each draft.

## 3. Verify pull requests and publish CI reports

[Implemented as local CI output and a read-only workflow example](ci.md). Hosted enforcement depends on repository settings. Use a trusted verifier and base policy. Test synthetic pull requests for all four [exit codes](../SPEC.md#4-evidence-and-release-policy), including a proposed policy change that hides a failing boundary. Require the CI decision, versioned JSON and readable summary to agree on every required ID and outcome. Include scope, assumptions, open work, witnesses and replay commands. Annotate the correct revision and line when known. Use a summary entry for unmapped findings. A repeated run must produce no duplicate annotations. Test fork submissions without write credentials.

## 4. Track evidence and regressions

[Implemented as local no-clobber model, induction and source snapshots](history.md). Retain immutable reports by revision, input identities and run settings. Replay a passing revision, a regression and a fix. Identify the first failing revision and affected IDs. Distinguish changed requirements and incomplete runs from fixes. Reject missing, truncated or mismatched evidence. Label unsupported replay formats explicitly.

## 5. Evaluate larger financial changes

[Implemented for serial events](../examples/reservations/README.md). Combine [settlement ordering](../examples/settlement/README.md) and [recovery](../examples/recovery/README.md) with competing refund keys. Reproduce duplicate credit, lost reservation and excess refund from reset. Compare with an independent ledger interpreter at zero, exact balance and maximum amounts.

[Implemented for two interleaved workers](../examples/interleaving/README.md). Separate reads from atomic commits. Test same-key conflicts and different-key competition against an independent serial ledger. Atomic external issuance remains an assumption.

[Implemented for a public synthetic v1 inventory](financial-evaluation.md). Freeze a versioned corpus with held-out cases. Follow the [evaluation guide](evaluation.md) and [cache benchmark](cache-benchmark.md). Report denominators, seeds, versions, timeouts, median and p95 latency, peak memory, solver calls and reuse. Require complete ID accounting, zero accepted known violations and zero disagreements with definitive fresh results before claiming improvement.

[Financial evaluation v2](finance-v2.md) adds reachability checks to all stateful cases. Preserve the original public holdout and v1 measurements.

[Fallible Rust comparisons](fallible-rust.md) cover checked debits and signed adjustments on one tuple wrapper. [Private helper calls](fallible-rust.md#follow-private-helpers) can be checked across an entire closed implementation. [Custom error codes](fallible-rust.md#distinguish-custom-errors) distinguish rejections. [Shared external traits](fallible-rust.md#use-a-separate-trait-crate) cover one declaration-only crate. General crate resolution and data-bearing errors remain open.

## 6. Review and delivery checks

[Signed approval records](signed-approvals.md) bind exact files to an independent reviewer under a current protected policy. Test policy rotation, expiry, tampering and role separation. A deployment still needs its own key custody, clock and rollback protection.

The [delivery example](../examples/delivery/README.md) separates dispatch, provider delivery and local acknowledgement. Reproduce a delayed duplicate after completion and reject a conflicting amount. Preserve the provider deduplication assumption explicitly.

The [two-slot example](../examples/inflight/README.md) checks delayed retries under a shared payment cap. Require a separate reply identity even for two equal refunds. Exercise both delivery orders and crash positions.

The [separate receipt example](../examples/provider-gap/README.md) compares recovery before and after a transfer using a final external lookup. It exposes both a missing payment and a duplicated payment when that observation is ignored.

The [late settlement example](../examples/late-settlement/README.md) keeps timed-out transfers pending until final resolution. It tests both blind retry and permanent suppression after a timeout.

The [receipt retirement example](../examples/receipt-retirement/README.md) counts multiple in-flight retries under one key. Check sender closure and complete drainage before retiring the receipt.

## 7. Check suggested Rust edits

[Implemented for one operator](rust-advice.md). Exercise an agent-proposed comparison change on a compiled threshold regression. Preserve all requirements and the original violation. Check that a proposal resolving that one input can still fail other inputs. Reject fabricated source, stale sessions and a passing target before any edit. Require the corrected candidate to satisfy every required claim and reproduce all earlier counterexamples on compiled functions. Keep files unchanged. The [offline audit](rust-advice.md#audit-a-saved-suggestion) now also rechecks the relationship between the two source reports and all original counterexamples. See [the source advisor](rust-advice.md).
