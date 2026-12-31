# Product roadmap

The [living rulebook](product.md) is the product direction. The stages below are proposed gates, not shipped screens, delivery commitments or authorization to begin work. [SPEC.md](../SPEC.md#1-product) sets the contract. Earlier [engine milestones](../SPEC.md#5-roadmap) and the integration inventory below record the foundation.

## Current priority

The owner's updated sequence puts [the current behavior map](decisions/0126-current-behavior.md), evidence-backed Q&A and an independently authored rulebook first. The [web preview](../app/README.md) includes selected examples of all three. GitHub review, local Git inspection and agent preflight are consumers of those rules. Expand verified coverage on previously unseen code while testing whether people can use and understand the rules. The [TypeScript results](../benchmarks/rulebook/fresh/README.md) replace a Rust-only feasibility plan. The human and independent completeness evaluation remains open.

After repeated use, evaluate production drift monitoring with explicitly mapped, minimized observations. Require consent, access controls, documented blind spots and false-alert measurements. Never send live traffic to replay a historical change. A later migration check must retain policy identity and re-establish evidence on each implementation.

## Proposed delivery stages

| Stage | Build or learn | Advance only when |
| --- | --- | --- |
| 0 · Try to disprove the idea | Run the [historical change experiment](rulebook-experiment.md). Start with an offline comparison of one real operation showing before, after, one replay per difference and an explicit remainder. Use a disposable review sheet before investing in UI. | The frozen evaluation meets the source coverage, completeness, brevity, comprehension, time and persistence thresholds. Report every unsupported pair. |
| 1 · Make decisions last locally | Connect the comparison to stable operation IDs and a versioned rule store. Support intended, bug, pending, split and explicit rule replacement. Give agents a read-only preflight over the same policy snapshot. | Replay an intended discount plus a rejected boundary change. A later agent edit is stopped before review. Test a stale approval, a contradictory rule, concurrent edits, rollback and a harmless refactor. |
| 2 · Host the GitHub review | Ship installation, scope preview, an advisory check, review cards, human identity and the rule history for a single repository. Start with deterministic money operations. | Reproduce a private end-to-end review with opt-in participants. A fork cannot select policy. Duplicate and out-of-order events produce one current check. Unauthorized changes, expired evidence, worker isolation failures and removal of access all stop the run safely. |
| 3 · Establish repeat use | Add owner routing, governed rule changes, evidence export and an optional required check. Track weekly decisions reused, active rules, elapsed review time, incomplete checks, disputed results, operating cost and false assurance. | Teams voluntarily keep the app on real changes across releases, can explain the scope and will pay for continued use. Enable blocking only per operation with explicit owner consent and a documented override trail. |
| 4 · Extend to cloud infrastructure | Start with quota, rate-limit or reservation semantics. Reuse the comparison, owner review, history and replay. Add explicit event order, state, retries and effect contracts as needed. | Show a real quota change, an unchanged control and a retry sequence on original code. Account for races, isolation and effects that could not be checked. A bounded trace stays bounded. |
| 5 · Survive a rewrite | Bind a second language to the same versioned operation. Prioritize the language found in real migrations. Recheck old and new implementations against each other and against the active rules. | An independent reviewer verifies the input and observation mapping. A deliberate units, error or rounding mismatch is caught. Missing semantics block equivalence. Human decision history survives the migration. |

### Hosting constraints

Keep the trusted control plane separate from the untrusted build. Request access only to selected repositories, read access to the necessary contents and PR metadata, and permission to publish checks. Verify event authenticity, bind the installation and commits, and fetch with short-lived credentials outside the worker. Never execute candidate workflows in the control plane.

Use one disposable isolated worker per untrusted build, with a pinned toolchain, offline reviewed dependencies, no credentials, no outbound network, read-only inputs, bounded CPU, memory, storage, runtime and output. Reject unsupported builds rather than granting a worker extra privileges. Validate outputs in a separate trusted checker. Separate tenant storage, restrict evidence access, redact sensitive examples and define retention, deletion and uninstall behavior before taking private code. AI access is optional and limited to explicitly permitted inputs.

### Language strategy

TypeScript is the first automatic repository adapter. [Decision 0124](decisions/0124-language-adapters.md) separates analysis and replay from shared rule identity, approvals, evidence, UI and GitHub integration. Preserve the existing Rust engine. Before adding another language, require an independently reviewed input and outcome mapping and the same regression, skip and replay tests. Prioritize languages based on real customer rewrites.

### Markets beyond cloud

The same review record may serve other fields. Aerospace teams would also need validated C or Ada semantics, requirements traceability, certification evidence and a tool qualification assessment. Chip verification teams would need hardware description languages, clock and reset semantics, temporal properties and integration with their existing design tools. Those are separate markets with different buyers. A GitHub Check or a Rust proof does not establish readiness for either.

### Decisions still open

- Which first operation should anchor the trial, and is the available Rust corpus representative of the intended users? Default to fee and rounding changes, with an explicit language decision after the feasibility screen.
- Who may approve a change in a customer organization? Start with an independent designated human owner. Decide whether high-impact exceptions require a second owner and how emergencies expire.
- Where may code and evidence run and persist? Compare isolated hosted workers with customer-controlled runners before taking private repositories. Start advisory and keep AI optional.

---

## Existing engine integration and acceptance criteria

The [offline fee review](fee-review.md) exercises the local workflow from policy review through history replay in one command. It uses a recorded suggestion and separate committed paths at one revision.

The [refund review](refund-review.md) exercises the stateful path from pinned policies and impact through a recorded repair, full payment histories and independent replay.

### 1. Compare Git revisions locally

[Implemented for one restricted Rust pair](revisions.md). Resolve the selected base and candidate to commit IDs. Record both paths, blob IDs, content digests and the protected specification revision. Test an unchanged file, an equivalent rewrite, the [fee threshold regression](fees.md), a rename, a deletion and a missing commit. Require identical per-claim outcomes to a direct comparison of the same bytes. Report unresolved inputs explicitly. Leave a dirty checkout unchanged.

[Fallible methods](fallible-rust.md#compare-commits-under-the-base-policy) use the same base-owned Git selection with a separate compiled comparison and audit.

[Repository checks](repository.md) run the base-owned list in full and report uncovered changed Rust paths and changed controls. This is explicit coverage. Inferring dependencies for arbitrary Rust remains open.

### 2. Discover dependencies and review requirement changes

[Implemented for explicit, typed graph files](../examples/graph/README.md#discover-affected-calls). Use [assembly](assembly.md) to resolve explicit modules across files. [Git module discovery](assembly.md#compare-committed-modules) checks explicit module paths and renames against one protected caller. [Rust caller inspection](rust-calls.md) compares ordered calls from one selected straight-line function with the explicit graph. [Paired caller checks](rust-calls.md#check-both-callers-from-git) use the same committed objects as module discovery. A [single-helper check](rust-helper.md) compares a selected restricted function to its modeled result under the approved precondition. [Combined source checks](graph-sources.md) require all helper definitions and the caller against one graph. [Git selection](graph-sources.md#check-a-candidate-commit-under-a-protected-graph) fixes that graph at the base and reads all Rust files from the candidate. [Repository graph checks](repository.md#include-a-caller-with-several-helpers) include all selected helpers in change accounting and replay. Repository-wide inference from arbitrary Rust remains open. Compare discovered dependencies with hand-labeled chains, diamonds and disconnected components. Account for every expected changed dependency and report extra edges. Unknown edges must trigger broader checking. Compare every selected run with a fresh full run and block adoption on any missed regression.

[Review committed state policies](state-review.md#compare-state-policies-from-git) to check the invariant, event roles and ordinary requirements at both revisions.

Use [committed policy comparison](revisions.md#review-committed-requirements-separately) to inspect the same commits as the source check. Use [baseline review](incremental-verification.md#2-review-the-requirements-themselves) and [exact model records](decisions/0028-approval-records.md). Show added, removed and changed claims separately from code edits. Exercise changes to guards, assertions, assumptions, scope, domains, observations, definitions and source identity individually. Each must invalidate stale approval. Reject copied flags and self-review. Retain the [independent review](decisions/0018-delegated-review.md), rationale and exact reviewed inputs.

[Draft comparison](agents.md#compare-two-drafts) checks two proposals against their own contexts and reports lost coverage even when both retain the same IDs and include valid examples. An independent reviewer still needs to check the intent of each draft.

### 3. Verify pull requests and publish CI reports

[Implemented as local CI output and a read-only workflow example](ci.md). Hosted enforcement depends on repository settings. Use a trusted verifier and base policy. Test synthetic pull requests for all four [exit codes](../SPEC.md#4-evidence-and-release-policy), including a proposed policy change that hides a failing boundary. Require the CI decision, versioned JSON and readable summary to agree on every required ID and outcome. Include scope, assumptions, open work, witnesses and replay commands. Annotate the correct revision and line when known. Use a summary entry for unmapped findings. A repeated run must produce no duplicate annotations. Test fork submissions without write credentials.

### 4. Track evidence and regressions

[Implemented as local no-clobber model, induction and source snapshots](history.md). Retain immutable reports by revision, input identities and run settings. Replay a passing revision, a regression and a fix. Identify the first failing revision and affected IDs. Distinguish changed requirements and incomplete runs from fixes. Reject missing, truncated or mismatched evidence. Label unsupported replay formats explicitly.

### 5. Evaluate larger financial changes

[Implemented for serial events](../examples/reservations/README.md). Combine [settlement ordering](../examples/settlement/README.md) and [recovery](../examples/recovery/README.md) with competing refund keys. Reproduce duplicate credit, lost reservation and excess refund from reset. Compare with an independent ledger interpreter at zero, exact balance and maximum amounts.

[Implemented for two interleaved workers](../examples/interleaving/README.md). Separate reads from atomic commits. Test same-key conflicts and different-key competition against an independent serial ledger. Atomic external issuance remains an assumption.

[Implemented for a public synthetic v1 inventory](financial-evaluation.md). Freeze a versioned corpus with held-out cases. Follow the [evaluation guide](evaluation.md) and [cache benchmark](cache-benchmark.md). Report denominators, seeds, versions, timeouts, median and p95 latency, peak memory, solver calls and reuse. Require complete ID accounting, zero accepted known violations and zero disagreements with definitive fresh results before claiming improvement.

[Financial evaluation v2](finance-v2.md) adds reachability checks to all stateful cases. Preserve the original public holdout and v1 measurements.

[Fallible Rust comparisons](fallible-rust.md) cover checked debits and signed adjustments on one tuple wrapper. [Private helper calls](fallible-rust.md#follow-private-helpers) can be checked across an entire closed implementation. [Custom error codes](fallible-rust.md#distinguish-custom-errors) distinguish rejections. [Shared external traits](fallible-rust.md#use-a-separate-trait-crate) cover one declaration-only crate. General crate resolution and data-bearing errors remain open.

### 6. Review and delivery checks

[Signed approval records](signed-approvals.md) bind exact files to an independent reviewer under a current protected policy. Test policy rotation, expiry, tampering and role separation. A deployment still needs its own key custody, clock and rollback protection.

The [delivery example](../examples/delivery/README.md) separates dispatch, provider delivery and local acknowledgement. Reproduce a delayed duplicate after completion and reject a conflicting amount. Preserve the provider deduplication assumption explicitly.

The [two-slot example](../examples/inflight/README.md) checks delayed retries under a shared payment cap. Require a separate reply identity even for two equal refunds. Exercise both delivery orders and crash positions.

The [separate receipt example](../examples/provider-gap/README.md) compares recovery before and after a transfer using a final external lookup. It exposes both a missing payment and a duplicated payment when that observation is ignored.

The [late settlement example](../examples/late-settlement/README.md) keeps timed-out transfers pending until final resolution. It tests both blind retry and permanent suppression after a timeout.

The [receipt retirement example](../examples/receipt-retirement/README.md) counts multiple in-flight retries under one key. Check sender closure and complete drainage before retiring the receipt.

### 7. Check suggested Rust edits

[Implemented for one operator](rust-advice.md). Exercise an agent-proposed comparison change on a compiled threshold regression. Preserve all requirements and the original violation. Check that a proposal resolving that one input can still fail other inputs. Reject fabricated source, stale sessions and a passing target before any edit. Require the corrected candidate to satisfy every required claim and reproduce all earlier counterexamples on compiled functions. Keep files unchanged. The [offline audit](rust-advice.md#audit-a-saved-suggestion) now also rechecks the relationship between the two source reports and all original counterexamples. See [the source advisor](rust-advice.md).
