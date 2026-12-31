# Drafting, critique and repair

Try these examples from the repository root with the release binary on PATH. The recorded examples are synthetic. They run without credentials. Only `review` without `--session` and commands explicitly given `--codex` can contact a provider. The deterministic checks run locally. Neither provider output nor a successful diagnostic approves requirements.

For TypeScript rule exports, use [local agent preflight](../app/README.md#agent-preflight) or the [optional Codex Stop hook](../app/README.md#optional-codex-stop-hook). They are independent of the Rust advice workflow.

## Inspect the implementation

```sh
parallax inspect-rust --spec examples/fees/spec.json --source examples/fees/after.rs
```

Supply a single standalone `pub fn` of at most 16 KiB with ordered `bool` or `u64` parameters and a `u64` return. The [input diagnostics](decisions/0106-rust-input-diagnostics.md) identify unsupported traits, implementation blocks, receivers, parameter types, return wrappers and additional items. Exit 2 leaves no inspection result. Removing a receiver or changing a type would describe a different program.

Add [`--spans`](expression-spans.md) to locate each source expression and follow the conditions needed to evaluate it.

Use [`--inputs JSON`](expression-spans.md#inspect-one-assignment) with the exact witness inputs for an interpreted path through the candidate. A null comparison was skipped.

This reads one [restricted Rust](decisions/0015-restricted-rust.md) function and the manifest input signature. Look for a strict comparison at 100,000,000, its two nearest neighbors and two possible multipliers. The JSON includes source and spec digests, the function and its lines, inputs, output type, translated expression, syntactic dependencies, possible assumptions and mutations. This grammar cannot mutate state. Comparison and multiplication sites have one-based line and column numbers. Scale limits ignore branch reachability. This inspection checks neither claim semantics nor compiled behavior. Use `compare` for paired verification.

## Draft and critique

All providers must use named objects for records, including nested proposals, annotations, fields and advice. Keep arrays for lists, expression operands and line ranges. Positional records are rejected. Use `--retain-ids` only with `--session`. Mixing it with `--codex`, `--recorded` or `--critique` exits 2 before reading the context or contacting Codex. See [decision 0054](decisions/0054-input-modes.md).

```sh
parallax draft --context examples/agents/context.txt \
  --recorded examples/agents/draft.json --critique examples/agents/critic.json
```

The [context](../examples/agents/context.txt) combines intent, documentation, existing IDs, Rust source and boundary tests. A [proposal](../examples/agents/draft.json) contains a v1 specification with unapproved claims and one annotation per stable ID. Each annotation cites inclusive, one-based lines, lists assumptions and gives positive and negative assignments. The hypothetical inputs and outputs use Boolean and unsigned 64-bit strings. Both examples must activate the guard. One must satisfy the assertion and one must violate it, with both defined.

Check the [critique](../examples/agents/critic.json) alongside the proposal. Preservation alone accepts two identically wrong fees. No example covers a non-enterprise customer above the threshold. A separate reviewer should also check units, rounding, overflow, omitted inputs and where prior volume comes from. The validator checks types, citations and concrete examples. It cannot establish the meaning of cited text, adherence to a previous ID scheme or completeness of coverage. Use `review-spec` against a trusted baseline to compare claims. An [independent agent](decisions/0018-delegated-review.md) can decide which requirements to approve.

The v1 result includes the context digest, provider, proposal and separate critique. Both are drafts. Recordings are caller-supplied and have no authenticated authorship. Live mode starts a separate critic session only after the proposed manifest passes local checks. Both sessions can use the same model and share blind spots.

## Check advice against the original requirements

For a single comparison edit, [`--focus-witness`](rust-advice.md#focus-the-advisor-on-a-compiled-example) uses the target’s compiled violation to rule out ineffective operators before requesting a suggestion. For a failing Rust pair, use the [Rust advisor](rust-advice.md). It changes one comparison in memory and rechecks the source pair. The following examples operate on model bindings.

```sh
parallax advise --spec examples/fees/spec.json --model examples/fees/correct.json \
  --id FEE-04 --recorded examples/agents/plan-advice.json
parallax advise --spec examples/fees/spec.json --model examples/fees/threshold.json \
  --id FEE-01 --recorded examples/agents/repair-advice.json
```

A fresh verification fixes the original inputs, outcomes and witness. For a proven or unknown required and approved target, the provider can suggest lemmas, assertions and invariants in prose and propose a case split. Only the case predicates enter the checker. For a confirmed refutation, the provider can explain the failure and propose a replacement model. The verifier replays the original witnesses and checks every claim against the same specification. A plan cannot replace an unresolved original claim.

Read the full `original`, proposed `advice` and deterministic `check` in the v1 output. See [strategy checks](strategy.md) for both stand-alone commands, eligibility rules and exit codes. No command writes a patch. Use [approval records](decisions/0028-approval-records.md) to bind an independent review to a particular model.

To check a saved model suggestion, retain the reply separately and use [`advise --recorded FILE --audit REPORT`](strategy.md#audit-a-saved-strategy) with the same target and inputs. The audit validates both copies of the original attempt, the complete suggestion and all strategy evidence locally.

When `advise --codex` exits 2, inspect the diagnostic before changing your login or retrying. An unknown ID, an ineligible target or a serialized request larger than 16 KiB stops before login. A login failure, connection error or malformed direct reply exits 3. The `provider` field records the selected mode even if no request was sent. See [decision 0060](decisions/0060-advice-input-errors.md).

If the recording is missing, the session directory is invalid or a reply exceeds 64 KiB, Parallax [preserves the original verification](decisions/0059-advisor-evidence.md). Expect exit 3, a diagnostic, the complete `original` report and null `advice` and `check`. A missing reply in a valid session directory still produces the pending request with exit 2.

## Work in an existing Codex session

Use the [Parallax skill](../.agents/skills/parallax/SKILL.md) in a Codex checkout to run a draft with an independent critic or to suggest a repair. For example, ask Codex to use `$parallax` with separate agents on `examples/agents/context.txt`, retaining IDs from `examples/agents/draft.json`. Codex uses the current session and its usual usage limits. The CLI itself stays local. It never opens another account session.

For a manual walkthrough, start in a private working directory outside the repository for responses. Run these commands from the repository root.

```sh
work=$(mktemp -d)
parallax draft --context examples/agents/context.txt \
  --retain-ids examples/agents/draft.json --session "$work"
```

An absent response returns exit 2 with a v1 `agent_request` whose status is `awaiting_response`. Give only its `prompt` to the author. Save the returned JSON object directly under the given `response_file` basename inside `$work`. Rerun the same command. Once the proposal passes the local checks, give the new request to a separate critic. Save its object and rerun to get the complete draft. Only the explicit waiting status is a request for work. Malformed proposals exit 2 without a new request. File errors and oversized replies exit 3.

For a single rule, use `parallax review examples/fees/rule.txt --session "$work"`. Give the one request to a reviewer. Save the raw JSON object containing `findings`, `ambiguities` and `boundary_cases` arrays. Rerun the command for a [validated draft](decisions/0048-review-session.md) bound to the selected text. Omitting `--session` starts the direct Codex client.

For an advisor, use the same procedure with one agent and a fresh model check on each invocation.

```sh
parallax advise --spec examples/fees/spec.json --model examples/fees/threshold.json \
  --id FEE-01 --session "$work"
```

Use an existing trusted directory, a fresh one for each independent run. Files are limited to 64 KiB. [Response names](decisions/0036-agent-session.md) change when task inputs change, including a different witness. A renamed response has no authenticated provenance. Keep the context, inputs, prompts and responses private. The optional prior proposal supplies only the IDs to retain. The checker allows additions and cannot establish unchanged meaning or independent authorship. Use `review-spec` for semantic comparison.

## Live subscription use

Install a Codex CLI compatible with [the adapter](../crates/parallax-agents/src/codex.rs). Direct calls require `codex exec --no-subagents` plus both multi-agent feature switches. CLI 0.180.0 accepts those options. Confirm `codex exec --help` lists the preference. The older 0.172.0-alpha.2 lacks it. The existing session path does not start a standalone client. Use `codex login` to sign in through ChatGPT if needed. Check `codex login status` for `Logged in using ChatGPT`. Use a writable Codex runtime directory for this signed-in account. The read-only sandbox applies to the agent's work. Codex still needs to initialize local state. Do not copy authentication files into the project.

The adapter requires JSON events from Codex. It preserves the configured HTTP and HTTPS proxy, no-proxy and certificate settings. If a managed proxy rejects CONNECT with 403, check whether the running environment allows `chatgpt.com`. Apply the change to the active chat and start a fresh request. Login status alone cannot establish connectivity. A historical cloud probe observed this denial during reconnection. A [transport error](decisions/0029-codex-transport.md) cannot become a proof or an accepted proposal.

Only send text authorized for the provider. Live calls can consume ChatGPT allowance.

- `parallax review examples/fees/rule.txt` sends one selected UTF-8 file for draft findings, ambiguities and boundary cases.
- For `draft`, replace both recording flags with `--codex`. The author receives numbered context lines. The critic receives those lines and the locally validated proposal.
- For `advise`, replace the recording flag with `--codex`. One request includes the model, manifest, target ID, outcome and witness if available. Witnesses can include sensitive input and output values.
- For `advise-rust`, one direct request sends the original specification, candidate source including comments, thresholds, target and compiled witness. The baseline text stays local.

Parallax [rejects ambiguous login output](decisions/0105-subscription-events.md), duplicate event keys, tool events and commentary without a final result. It forces ChatGPT authentication, clears inherited API keys and ignores user configuration for execution. Each request uses stdin and an ephemeral read-only working directory with shell tools, apps, plugins, browsing, web search, memories and nested agents disabled. No Parallax retry or API-key fallback. Authentication, execution and output share a 120-second deadline per request. Selected text or the serialized advice input is capped at 16 KiB. Each response or recording is limited to 64 KiB. The critic additionally receives the validated draft. Provider failures exit 3. Invalid recordings exit 2, and file or size errors exit 3. Service-side retention and correctness remain outside these guarantees.

## Revise a draft with the same interface

Use this mode when the observation names, types, order and scope must stay fixed. Supply the earlier raw proposal and its original context. Here the intent document stays unchanged. For a new document, change only `--context`.

```bash
work=$(mktemp -d)
parallax draft --session "$work" --context examples/agents/context.txt \
  --revise examples/agents/draft.json --previous-context examples/agents/context.txt
```

Expect an author request with exit 2. Follow the [session exchange](#work-in-an-existing-codex-session) using the same command for both replies. The author receives the new context plus prior IDs, scope and ordered fields. Keep this information private. Parallax validates the old proposal against the old context and the new proposal against the new one. If the reply drops an ID or changes the interface, the command exits 2 without a critic request. Both tasks depend on the exact prior context bytes.

Use `--retain-ids` instead for intentional interface changes. Never combine the two modes. Each proposal is limited to 64 KiB and each context to 16 KiB. File, size and context decoding errors exit 3. The final successful draft is advisory. [Compare the drafts](#compare-two-drafts) to review changed formal claims and assumptions even after successful critique. See [decision 0062](decisions/0062-draft-revision.md).

## Compare two drafts

After drafting, keep the raw author proposal and matching context for each revision. Use the JSON object in `proposal` if you saved the full draft response. For exact reply digests, keep the original reply bytes. The comparison runs locally and accepts no provider flags.

This example uses Bash, jq, Z3 and the release binary. It changes the discount test from strict to inclusive and moves the preservation examples one cent below the threshold. Both examples still pass. Both IDs remain present.

```bash
d=examples/agents
work=$(mktemp -d)
jq '.spec.definitions[0].value.and[1] = {le: [{u64: 100000000}, {ref: "monthly_volume"}]}
  | .annotations[0].positive.inputs.monthly_volume = "99999999"
  | .annotations[0].negative.inputs.monthly_volume = "99999999"' \
  "$d/draft.json" > "$work/revised.json"
parallax compare-drafts --before "$d/draft.json" --after "$work/revised.json" \
  --before-context "$d/context.txt" --after-context "$d/context.txt" \
  > "$work/comparison.json" || test "$?" = 2
jq '.status, .annotations[0].changes,
    (.review.claims[] | select(.id == "FEE-01") | .checks[] |
     select(.purpose == "lost_coverage") | .witness.inputs)' "$work/comparison.json"
```

Expect `changed`, edits to both examples and an enterprise customer at exactly 100,000,000 cents. Read the full `review` for every ID, including additions and deletions. The solver checks for undefined guards, lost coverage and weaker assertions in that direction. Observations are symbolic. No implementation is executed. Each changed formal expression needs review even if the solver finds no witness.

The `annotations` list matches IDs across drafts. It flags moved line ranges, changed text at a fixed range (`citation`), assumptions and examples. `context_changed` compares all bytes, including uncited edits. Keep reports private. They contain both annotations and the specifications. Each context is limited to 16 KiB and each raw proposal to 64 KiB. `--timeout-ms` defaults to 5,000 per query.

Exit 0 means unchanged drafts, including identical context bytes. JSON formatting and claim or annotation order can differ. The nested review still exits 2 because drafts are unapproved. Exit 2 means changed, unresolved or invalid input. Exit 3 means a file or tool failure. Invalid inputs and read errors can stop before JSON output. No result grants approval. See [decision 0061](decisions/0061-draft-comparison.md).

## Ask for advice on a state transition

Add `--system FILE` to `advise` to freeze the [stateful manifest](strategy.md#include-state-invariants-in-a-proposed-edit-or-split). A required, approved business claim, IND-BASE or IND-STEP can be the target. The advisor sees the expanded requirements, including both generated claims. Distinguish a failed inductive step from a concrete history beginning at reset.

This example constructs a synthetic recording from a known fix. Use Bash with the release binary, Z3 and jq on PATH.

```bash
set -eu
work=$(mktemp -d)
d=examples/receipt-retirement
args=(advise --spec "$d/spec.json" --model "$d/closed-only.json" --system "$d/system.json" --id IND-STEP)
printf '{"explanation":"Require both closure and drainage.","hints":[],"plan":null,"replacement":%s}\n' \
  "$(cat "$d/safe.json")" > "$work/reply.json"
parallax "${args[@]}" --recorded "$work/reply.json" > "$work/result.json"
jq -e '.version == 2 and .original.decision == "fail" and .check.replacement.decision == "pass"
       and [.check.diagnoses[].id] == ["RET-05","IND-STEP"] and all(.check.diagnoses[]; .repaired)' "$work/result.json"
parallax "${args[@]}" --recorded "$work/reply.json" --audit "$work/result.json" |
  jq -e '.version == 2 and .exit_code == 0 and .check.original.queries_replayed == 22
         and .check.follow_up.queries_replayed == 22'
```

For a real [Codex session](#work-in-an-existing-codex-session), replace the recording flag with `--session DIR` on the initial request. Keep the raw reply private for a later local audit. A new system or specification, including a change in whitespace, invalidates the task filename even when the expanded requirements remain identical. The v1 waiting request and ordinary v1 diagnostics are unchanged. Stateful advice and its audit use v2. A missing reply or a provider error cannot authorize an edit. Direct `--codex` still requires explicit selection and sends the expanded specification. The 16 KiB advice input cap includes the generated claims. See [decision 0092](decisions/0092-state-advice.md).
