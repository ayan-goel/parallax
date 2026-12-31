# Parallax web app

Use Node 24.22.1 from this folder. Run `npm ci --ignore-scripts`, `npm test`, then `npm run dev` and visit http://localhost:4173. For the compiled interface run `npm run build` followed by `npm start`. No login or AI key is needed for the playground.

## Guided loan demo

Choose **Guided demo** in the navigation or open [the local walkthrough](http://localhost:4173/#tour). The [script and setup checklist](../docs/loan-demo.md) cover the fixed public revision, editable loan terms, approval, rule export and reversible change. The demo uses the version 5 checker without contacting a planner. It does not affect your other projects.

## Map, Ask and Rulebook

Start on **Behavior map**. Open an entry to inspect the sample checkout or choose **Ask a question** to try a specific input. On a phone, use **Menu** to switch views. For your own code, select **Add repository** (**Add repo** on a phone), paste a public GitHub URL and choose **Build map**. See the [interface checklist](../docs/interface-review.md). The map reads up to six files initially, prioritizes likely quantitative functions, lists remaining TypeScript paths and lets you inspect them on demand. Refresh to check the current revision. Public archives are limited to 16 MB compressed and 96 MB expanded. Oversized repositories can use the [public tree and selected files](../docs/decisions/0135-large-maps.md) at the same pinned revision. For very large trees the map shows only the selected subtrees and explicitly marks the missing scope. Availability depends on GitHub access and rate limits. Only regular source files are read. Maps show the source path, flag likely tests and examples and let you choose between similarly named operations. The private path requires an installation. Subscribe to push events for default-branch refreshes as well as the PR events below.

In **Ask**, try “Can a refund exceed the charge?” on the sample. Only an available Rust engine and Z3 can establish the selected upper bound. See Evidence & limits. Try “What does shipping cost for a member at $100?” and change 100 to 101. You can also ask “What does refund return for charge 30 and requested 50?” or “What does transfer return for 501?” The matcher recognizes a few precise question forms and looks up the recorded input. Extra conditions such as “on weekends” remain unchecked. The ordinary flow does not use a model. A paired personal preview can request a proposal if those checks leave a question unanswered.

Use **Create rule** or **Protect a limit** to protect a selected result or checked upper bound without a PR. The input range and structured choice control enforcement. An installed repository requires approval by a second maintainer. The sample and public read-only previews store personal choices with no power over upstream code. A new expected value may deliberately disagree with current behavior. Export the rules for local preflight.

Open Transfer limits and enter 500. Pick **Create rule**, enter Declined and explain the desired outcome. Rulebook shows Broken immediately because the sample code returned Approved. Go back to Ask and enter “What does transfer return for 500?” The recorded result and the required result appear together. Follow the active rule to its scope and author. Ask about 501 to see a different input without the 500 rule. Retire the example rule with a reason after the trial. Status refers to the displayed map revision. A refresh may change it. A scenario can match only with the same observation and test setup. Browser-only playground examples have their own checks.

## Try a real repository

1. From **Add repository**, select **Delivery fees**, then **Build map**. This fills in `tvntvn13/wolt-calculator`. No account is needed. The public view reads the default revision at the time you connect.
2. Choose **Ask a question** and enter **When is delivery free?** At the [tested revision](https://github.com/tvntvn13/wolt-calculator/tree/e157694cc8e19405e70aabc84d75d4c7ce225986) two recorded orders had a cart value of 200 and 10. Their delivery fees were 0 and 2. The examples do not prove the exact threshold or establish units. Open **Evidence & limits** to inspect the original setup.
3. Select **Create rule** on one row. Review the result and edit the wording. The preview saves an expectation in your personal session. Returning to the same question links that case to the rule. The original setup and one observed result are enforced. The sentence alone has no effect.
4. To try a new amount, add `Ammar-32-dev/indian-financial-calculators`. Ask **How much interest do I pay on 100000?** Review principal 100000, enter annual rate 5 and term 2 years, then choose **Run example**. At the [tested revision](https://github.com/Ammar-32-dev/indian-financial-calculators/tree/f94713508e700216de8ecb5e3618d99e8efbabe4), the returned total interest was about 5,291.34. Exact result shows the raw numbers. Saving a record protects all its fields. Refresh the map and check Rulebook again.

Use synthetic values only. The [direct call checks](../docs/decisions/0139-first-use.md) and [additional scenarios](../docs/decisions/0140-assumptions.md) support selected entry points. A failed configured range on a closed function stays unchecked. The form shows the other parameters because a principal alone cannot determine interest. These are results of the repository code. They cannot determine a personal financial obligation. Questions use a limited set of patterns. **Not checked** may show a code location or a file to try. Source clues alone cannot tell you whether a reimbursement is authorized. See the [first-use trials](../benchmarks/rulebook/usability/README.md) for the failures as well as working paths.

## Questions with missing inputs

On **Add repository** choose **Loan payments** or **Approvals** to fill in a real public URL. Press **Build map** and open **Ask**. You can also paste another public repository or use the installed GitHub App. Refresh older maps before trying the new controls. The suggestions and answers come from the current revision. These examples were checked against the revisions in the [measurement](../benchmarks/rulebook/questions/README.md) or in the [earlier walkthrough](../benchmarks/rulebook/usability/README.md).

* Add `PraveenMarappan/Lend-Easy` and ask **What is the monthly payment on 100,000 at 8% for 5 years?** The calculation returned about 2,027.64 using 60 months. **How much interest do I pay on 100000?** asks for a rate and term. At 8 and 60 months, the same function returned about 21,658.37 in total interest. This is a simulated form. The calculation runs without rendering the rest of the page.
* Add `MohitSutharOfficial/odoo-expense-management` and ask **Can a manager approve an expense?** Review the two source locations separately. Try **Can a manager approve their own expense?** These are synthetic requests checked by functions in the repository. Only the illustrated case can become a rule.
* Add `quietnotion/movetoisrael` and ask **What is the tax on 80,000?** Select US state tax and CA. The example returned 4,800. The state choices come from the project. Nothing here establishes actual liability.
* Add `x64Bits/paypal-fee-solid` and ask **How much is the fee on 100?** Type a sample percentage of 3.25. The two settings returned 3.67 and 3.55. The simulated browser does not read real settings. The result describes this calculator, with no claim about a payment provider.

Review the structured inputs before saving. A rule created from a simulated form, record, setting or schedule needs the version 4 agent reader in this checkout. Older rules remain compatible. The [assumptions contract](../docs/decisions/0140-assumptions.md) explains what gets exercised and which effects stay outside the check.

## Personal Codex preview

The **Tax with Codex** shortcut is available under **Add repository** in a paired browser. Choose it, press **Build map**, then ask **How much income tax on 50000?** The example uses the public `mandnArgiTech/IncomeTaxCalculator` repository. The default branch may change. The planner can make a different proposal or decline.

1. If the ordinary map cannot answer, Codex receives your question and selected public source excerpts. Use only synthetic inputs. The planner's proposed interpretation is unverified. Check whether the amount, tax year and regime describe the example you want.
2. Review the function, exact arguments, simulated state, stand-ins and selected output. **Discard** ends the test. **Approve and run** checks this one example in isolation. The model cannot supply the observed value. No account, database or external provider is contacted by the guest.
3. A successful result is **Tested**. The example I tried returned zero annual tax for a hypothetical resident earning ₹50,000 in the selected new regime. A successful call does not establish that the full application recommends that regime.
4. If the result should stay true, enter a reason and choose **Save rule**. Repeating the question shows the saved example and its current status. Use the version 5 preflight reader from this checkout for exports with Codex cases. These personal rules have no effect on the public repository.

### Operator setup

The integration is optional and disabled by default. The current preview uses a private Blob cloud computer with the Blob CLI, one dedicated GPT-6.3 Astra Codex session at max, and the operator's active ChatGPT plan. There is no API-key fallback. The provider checks the weekly reserve before dispatching. It refuses new calls at 5% remaining or when the account state cannot be verified.

On a fresh trusted personal computer, inspect the request with `node scripts/agent-setup.ts --describe`. An authorized operator can start the dedicated worker once with `node scripts/agent-setup.ts --start` from the project session. Retain the returned process identifier privately as `PARALLAX_CODEX_SESSION` for the Node service. Use the same data directory for the service and its sign-in command, `node scripts/agent-signin.ts`. Configure the private preview to open the command's final path in the operator's browser. That path grants access to the plan for this browser session. Never share or log it. The web server cannot create a model session. Keep the worker dedicated to this purpose and remove the variable to disable it.

The public repository preview is the only supported target. Review [the contract and limitations](../docs/decisions/0141-personal-planner.md) before enabling it. The production image does not contain the Blob CLI or a personal account. Vercel and Railway deployment will need a separate, isolated model provider with user-specific billing and consent. [The automatic evaluation](../benchmarks/rulebook/automatic/README.md) includes the misleading answer and abstentions. Recheck the recorded calls without sending a model request using `node scripts/recheck-agent.ts`.

## Playground

Paste one named TypeScript function or exported const arrow per side. Keep the same name and argument order. Use typed numbers, strings, booleans, homogeneous literal unions or dense number arrays. Compare explicit values or inclusive integer ranges. The default number range is 0 through 1,000. Choose **Edit inputs** to change it. For custom fractional inputs switch the range to a list. The tool compares JavaScript runtime outcomes after stripping types. It does not type-check a project.

A review can retain a new output or require the original output for just one input or the selected group. Examples are stored in this browser. Playground source is sent to the analyzer but is not saved in the rule. Never paste secrets. Keep real customer data out of examples.

Only the declared outputs on tested inputs are covered. Sampling, unsupported syntax, runtime limits, signed zero and non-finite outputs do not yield a general proof. Do not equate the bounded comparisons here with the Rust CLI's formal model results.

## Review a sample pull request

Open **Pull requests**, then **Review sample PR**. Mark the $100 boundary as Bug, explain why, then apply the sample fix. Accept the other price change as Intended. Simulate the merge and try the next edit. Your review decisions and history remain available in that browser session. No GitHub account or external writes are involved.

## Private GitHub App setup

The live workflow requires an owner-operated GitHub App and a public HTTPS origin. No registration is required for local use. Register the callback at `/api/auth/callback` and webhook at `/api/webhook` under the public origin. Request repository contents and pull requests read-only, metadata read, and Checks write. Subscribe to pull requests, installation and installation repository events. Install only on selected repositories. Configure the server with PUBLIC_ORIGIN, GITHUB_APP_ID, GITHUB_APP_SLUG, GITHUB_CLIENT_ID, GITHUB_CLIENT_SECRET, GITHUB_PRIVATE_KEY and GITHUB_WEBHOOK_SECRET in the hosting secret manager. Never put these in frontend environment variables. Installations need the webhook to reach the service. A maintainer with write access signs in with GitHub and selects a repository under **Pull requests**. Permission is rechecked for each request. Use Check PR for already-open changes.

A protected base may declare up to six files in `.parallax/typescript.json`:

```json
{"version":1,"operations":[{"path":"src/shipping.ts","unit":"usd","domains":{"subtotal":{"min":0,"max":200},"member":{"values":[false,true]}}}]}
```

The example bounds are integer dollars. Use explicit lists for fractional inputs. A protected rule stores expected outputs on the actual reviewed inputs. A reviewer other than the PR author records a reason and selects either the whole change group or one input. Bug keeps the old outcome and flags the PR. Intended is held for a verified merge. New commits supersede pending decisions. Conflicts require explicit retirement of the prior rule. After reviewing a generated sample, Samples reviewed still requests attention in GitHub. Keep the check advisory. Code, example values, identities and reasons are sensitive. Run one server with DATA_DIR on a private durable disk, protect backups, and review retention before onboarding customers. This preview does not provide enterprise audit integrity.

## Evidence and repository access

In **Pull requests** paste a public GitHub pull request URL to try a read-only review. For example, https://github.com/omgovich/colord/pull/199 shows a rounding change. Inspect the changed fields or expand the group to see exact before and after values. Long lists of unverified test callbacks remain available under Test files. No installation is needed. The service reads the two commit snapshots and never posts on public previews. URL review is subject to GitHub rate limits. Preview decisions are private to the browser session and cannot change the upstream repository. Installation-backed checks use the app token instead. Both paths inspect changed .ts, .tsx, .cts and .mts files automatically. A protected configuration is optional. The initial budget is 100 PR files, twelve automatic files and up to twelve top-level operations per file. A limit leaves explicit unchecked work.

- **Proven equal** requires the Rust release binary and Z3. Set PARALLAX_BIN to the trusted absolute executable if outside this repository. Currently covers only translated equality of Boolean and bounded nonnegative safe integer selections. It neither approves the rule nor proves arbitrary JavaScript. Without a solver, comparison remains available.
- **Tested** means examples only. Automatic mode generates inputs from type hints, constants and nearby tests. Some observed values require [stateful examples](#stateful-examples). It can isolate a declaration, excluding module initialization, when unrelated imports prevent whole-module replay.
- **Not checked** means no reliable comparable result. Expand Evidence & limits on a map entry or Unchecked inputs in a change to inspect [omitted generated inputs](../docs/decisions/0128-partial-observations.md). They count as gaps even if all displayed comparisons match. A changed function may be a parent of another changed function. Nested counts do not mean independent assertions.

Automatic dependency access is bounded. Relative modules can be read up to depth three. For installed repositories only, an operator can opt in named packages via comma-separated PACKAGE_ALLOWLIST. A lockfile SHA-512 pin and the exact public registry archive are required. The prefetcher reads JS files in memory, never installs scripts and rejects custom registry URLs, export maps and large archives. Execution cannot fetch missing packages. Unsupported dependencies require a reviewed scenario or remain gaps.

In the protected base configuration, a scenarios array may accompany operations. Each item selects a path, changed symbol, title, inputs and a probe defining a function named observe. The following illustrates an input that needs an object. No test code runs on Node. Probe code runs inside the same guest as the selected module. Treat evidence from a probe as a limited observation. Inspect the exact fixture and any mocks before relying on it.

```json
{"version":1,"operations":[],"scenarios":[{"path":"src/fees.ts","title":"Single unit checkout","symbol":"quote","inputs":[{"price":0},{"price":100}],"probe":"function observe(price) { return quote({price, quantity:1}) }"}]}
```

## Agent preflight

Use the trusted Parallax checkout, never tools selected by a proposed change. From app/:

```bash
node scripts/inspect.ts --repo /path/to/repository --base refs/heads/main --head HEAD --json
node scripts/check.ts --repo /path/to/repository --rules /private/parallax-rules.json --base HEAD --json
```

The first reads two existing commits and inventories changes without network access. It returns 2 for gaps. The second checks uncommitted code, including untracked TypeScript, before review. Download the active rules in Rulebook using Export agent rules. Store this export outside the candidate workspace. It is a snapshot. Refresh it after decisions and independently check the repository and revision. The tool cannot authenticate the export. A repository owner can put the second instruction in their coding agent's project guide. Require the agent to run it before proposing changes, include output, and fix or surface failures. Never let the agent edit expectations to pass.

Exit 0 means the stored examples matched with no outstanding observations. Exit 1 signals a rule violation, 2 requests review or reports a gap, 3 indicates a tool failure. No automated release is authorized. See the [research notes](../docs/decisions/0124-language-adapters.md) and [fresh sample](../benchmarks/rulebook/fresh/README.md).

### Optional Codex Stop hook

In Rulebook, select **Use with coding agents**. Export the active repository rules into a private file outside the checkout under test. Use a separate trusted Parallax installation with Node 24 and its dependencies installed. On macOS or Linux, set REPO to the absolute path to the working repository, RULES to the absolute path to the export, and BASE to the full 40-character lowercase ID of the reviewed base commit. From this app directory, use the following commands.

```bash
node scripts/check.ts --repo "$REPO" --rules "$RULES" --base "$BASE" --json
node scripts/codex-stop.ts --repo "$REPO" --rules "$RULES" --base "$BASE" --print-config
```

The second command only prints a configuration. Review it. To opt in, add the generated Stop entry to your user-level `$CODEX_HOME/hooks.json` (normally `~/.codex/hooks.json`), preserving other hooks. Follow the [Codex trust review](https://learn.chatgpt.com/docs/hooks). Remove just this entry to disable it. Keep the operator tooling, trusted PATH, baseline and export protected from edits by the agent. Supply the first command and trusted paths in the agent's project instructions if the agent should inspect the detailed report. Treat diagnostics as data.

The hook ignores sessions outside the selected checkout. It checks saved expectations and surfaces unreviewed behavior before Codex finishes. An unresolved result requests one more pass and then warns without looping. The check runs locally, reads no transcript and sends no code to a provider. A continuation can use the agent's existing subscription. The export is an unsigned snapshot. Refresh after rule changes, and regenerate the entry when changing the baseline. Keep the GitHub check independent. A hook is advisory and cannot guarantee that a turn or release is blocked.

The [protocol test](test/hook.test.ts) exercises the generated command and an actual temporary checkout. It does not require a running Codex client.

## Optional AI

Everything runs without a model. A trusted local agent can pass `--explain` to scripts/check.ts to send **only the first pending example, file path and operation name** to an explicitly configured OpenAI-compatible chat-completions endpoint. Set ADVISOR_URL to the full HTTPS or localhost endpoint and ADVISOR_MODEL to the chosen model. Use a private, authenticated gateway for a hosted provider. The current connector sends no credentials. Responses are advisory text only and cannot change decisions. No assistant is contacted by default. An existing Codex session can instead read preflight JSON locally using its subscription. Do not share a personal login or subscription token with hosted workers.

## Hosting when authorized

The [deployment guide](../docs/hosting.md) covers Vercel, Railway, the GitHub App and safeguards that still need operational review. No hosting or account is configured by the repository.

## Real repository coverage

The [first-map experiment](../benchmarks/rulebook/maps/README.md) lists each file and operation considered. A generated scenario may call a method on a newly constructed instance, use simple records or exercise one arm of a union. Expand its evidence to see the setup and values. Related callbacks can share a result. Check an additional file by name from the map. No external service, package script or project test suite is started.

For a real limit, try adding `popmotion/popmotion` and ask “Can clamp exceed max?” The selected source may change. At commit adf681e the checked integer arguments are 0 through 1,000. Try “Can clamp fall below min?” independently. See the proof scope, which can differ from the sample inputs. These claims assume native Math, supplied arguments and the displayed TypeScript translation. The app also understands selected constrained generic parameters, template literal alternatives and bounded lists of strings in repository code. New exports with a lower bound or a module projection require the version 2 preflight reader in this checkout.

Try `xxczaki/cashify` on Map. At commit 7bc0071, “What does convert return for 12 from USD to GBP?” identifies a single test scenario. The amount, currencies and rate table are part of the evidence. The result uses a test fixture and is not a live exchange quote. The adapter reconstructs calls from literal argument data. It neither starts the repository test runner nor verifies everything asserted by the tests.

Some generated calls exercise values on either side of a rounding boundary, imported input records and default exports. You can try `bpierre/dnum` for integer arithmetic. An output ending in `n` denotes a JavaScript BigInt. It is stored as exact decimal text for replay, and remains tested only. [Version 3](../docs/decisions/0134-boundary-inputs.md) is required for rules containing these values, plain record outputs or anonymous default bindings.

## Stateful examples

When a nearby repository test has an eligible setup, the map can replay the statements leading to a value check. Select a test case to inspect its observed output and write an expectation. Example cases can share a single underlying observation. The displayed output is the value of the selected expression. The operation being exercised may be one link in that sequence. The service does not run entire test frameworks. See [setup assumptions](../docs/decisions/0136-test-setups.md).

Try `evert/bigint-money` and ask “How does Money.toFixed work?” Use the rows to inspect the supplied values and observed formatted strings. For a case derived from a previously released test, its original setup remains bound to any decision you save.

### Local native worker

The optional [offline runner](../docs/decisions/0137-native-cases.md) works on committed states. Use a trusted local Docker installation and an existing Linux Node 24 image with coreutils at a reviewed image ID. The runtime job has no network. This tool is separate from the hosted service. Do not mount a Docker socket into the API.

From app/, set REPO to the repository root, PATH_IN_REPO to a TypeScript source path and IMAGE_ID to a local immutable sha256 image ID. BASE and HEAD_REV are local commit IDs. The checker never looks up remote branches.

```bash
node scripts/native-cases.ts --repo "$REPO" --path "$PATH_IN_REPO" --base "$BASE" --head "$HEAD_REV" --image "$IMAGE_ID"
```

Omit --head to inspect a single revision. If the operation requires packages, pass --pins and --cache from trusted paths outside the working repository. Prepare with --prepare separately to read the exact approved public registry archives. Use the same arguments without --prepare for offline replay. Pin every runtime dependency. The [reproduction guide](../benchmarks/rulebook/state/README.md) shows a complete example. Exit 2 means gaps, including functions outside supported test cases, and exit 3 means the worker failed. No rule approvals or release decision are made.

## Discover more from tests

When the map finds a possible connection to an unchecked file, open **Follow the repository’s tests**. Inspect the suggested source paths and choose **Check more files**. The next batch runs against the same revision. Only observed results appear as tested. A refresh checks the latest branch and prioritizes paths with saved rules. A rule made from a replay keeps the earlier scenario even if a contributor removes that test.

Try `JDIZM/compound-interest`. After checking the suggested files, ask “What was contribution per month when target was 50000?” At the measured revision the five-year examples give 793.05 at an annual rate input of 2 and 680.49 at 8. Choose a row to inspect its exact input and output. A result applies only to those inputs. A rule created from the record stores all its fields.
