# First map on unfamiliar TypeScript projects

Use the [fixed order](selection.json) and the unchanged six-file public map at the listed baseline. Three purposes define the selection before collection. The groups include finance and storefronts, utilities and UI or state. Use public GitHub default revisions, pin each archive on its first read, and keep failures. No replacement or screening on accessibility or TypeScript shape. These are convenience samples. Leave the separate historical experiment and its reserve alone.

Run discovery, change the adapter and remeasure on the same paths. Run the baseline and candidate against replication only after that change. Use the resulting gaps to choose another improvement. Check transfer only after that improvement. Report against the original selected functions on the same commits. No supplied probes, fixture editing, customer scripts, network during replay, checkout, paid models or keys.

Count every named and nested body on selected paths. Credit a body only for its own observed outcome. Callbacks exercised only through a parent are listed separately as unchecked. Count non-body paths, unread sources, unindexed paths, repositories with a checked operation and the first answer the question matcher can support. Keep failures where a project cannot connect. Report proofs by specific property and scope. Tested examples, assumed inputs and limitations must remain distinct. This experiment measures the initial map only. It cannot replace the historical changed-function denominator or establish human comprehension.

## First round

[Discovery](discovery-baseline.json) began with 19 direct observations and 15 answers among 253 bodies across five repositories. [Typed calls](discovery-typed.json) raised that to 52 observations and 52 answers. Of 103 top-level declarations, 41 had results. The rest of the gain included 11 getters on a fresh instance. Two projects had any usable observation before, all five afterwards. Money calculations in Dintero are still unavailable. Its one observed operation was a formatting helper. Its 104 bodies include 44 in a test module. We did not drop them.

[Replication](replication-baseline.json) began with 30 observations and 28 answers among 230 bodies in five more repositories. [Typed calls](replication-typed.json) reached 43 observations and 43 answers. Those are 43 of 120 top-level declarations. All five had at least one result even before the change. Neither group had any proofs. In each group one observation covered just one input. An answer here means the literal operation-name question produced a linked example. It is a mechanical check, not a rating from a human. Neither group estimates repository-wide coverage.

Each JSON row lists the commit, selected paths, non-body entries and every function including nested declarations. A reason for a tested body describes the proof gap. A reason for an unchecked one describes the replay obstacle. Separate functions may share paths and callbacks. The adapter now identifies arrow properties by class and property name. Compare by file and source position for those cases. Use [the decision](../../../docs/decisions/0131-typed-calls.md) for interpretation.

## Reproduction

From app/ with Node 24 and installed dependencies, use a new private cache directory. The fetch mode only reads anonymous GitHub archives and validates the pinned TypeScript/JavaScript file cache. The run mode only reads this local cache. Replace discovery with replication for the second group. Node and the worker use the same restrictions as the web map.

```bash
cache="$(mktemp -d)"
node scripts/maps.ts discovery "$cache" fetch
node scripts/maps.ts discovery "$cache" run
```

The baseline is the release in selection.json plus the measurement script and archive injection point only. Earlier result files freeze that version. No sources or dependencies from examined repositories are included. The selection file digest before capture was 11c078a9c4f8c9766eaf253150c0cbd116673dd87c4a594d4ff66ad4db0961c3. This is an internal record, without an external timestamp.

## Second round

The next adapter change handles constrained primitive generics, a narrow set of mapped and template literal types, and bounded string arrays. On [discovery](discovery-bounds.json) the total remained 52 of 253. On [replication after tuning](replication-bounds.json) it rose from 43 to 60 of 230, including two lower bounds. The extra proof metadata counts operations with a specific theorem **within** the observed count. Those operations are not wholly verified.

On five new repositories the [transfer baseline](transfer-baseline.json) and [updated map](transfer-bounds.json) each had 9 observations across 49 bodies. Three of five repositories offered any answer. One was a JavaScript project with no eligible TypeScript paths. The new build proved one upper bound in Popmotion. This is a failed transfer for example coverage even though the proof machinery carried over. The biggest remaining problems include class collaborators, structured call inputs, callbacks, browser-specific dependencies and applications that require state. Utility helpers account for some successes in commerce projects.

All three new facts concern clamps. On the displayed integer domain, Floating UI and maath returned at least the first lower bound they apply. Popmotion returned at most its upper argument. All arguments varied independently from 0 to 1,000. There is no ordering assumption on the two endpoints. An unconditional bound in the other direction would be wrong for inverted endpoints. [Decision 0132](../../../docs/decisions/0132-numeric-limits.md) explains the limited claim, source assumptions and the difference between a model proof and a checked example.

An [additional group](additional.json) was named only after seeing these results. Its SHA-256 before capture is a94e9a46063f753e8d55d2ec7923dc71beccc950eb64bccdafa40597d7b04549. These five are for evaluating a follow-up to the transfer failure. Keep their scores separate from the first fifteen.

## Third round

The [new call adapter](../../../docs/decisions/0133-literal-inputs.md) produced 55 direct observations on [discovery](discovery-calls.json), 62 on [replication](replication-calls.json), and 13 of 49 on [transfer after tuning](transfer-calls.json). Cashify went from no results to a parser, a method and a standalone conversion. At 7bc0071 its existing test provides the EUR-based GBP and USD rates of 0.92 and 1.12. Converting 12 from USD to GBP returned 9.857142857142856, matching the numeric result written in its test. This verifies a particular scenario. The rate lookup and constructor still have no independent observations.

The [additional baseline](additional-baseline.json) gave 28 of 433 bodies with examples. The [previous adapter](additional-bounds.json) reached 46 and the [new version](additional-calls.json) also reached 46. The data-only input change helped the known finance case but added no example in these five new projects. That distinction matters. Only 37 of the 46 had an unambiguous direct answer by name. Of the 433 bodies, 116 were test callbacks in one small library. Four projects had at least one example and no property was proved. No callback count was converted into an independent observation.

A [separate paired plan](paired-plan.md) tests tagged releases with the same automatic comparison code. The selection file digest was c11f6d3dd0990049e49b9b9ceb806b2af61b73f715c990427a8f322ad09ebac3 before tag lookup. The [release ledger](pairs.json) and [snapshot pins](pair-pins.json) keep a comparison outside the size or ancestry limits and a JavaScript-only version pair visible. Three pairs contained 18 changed TypeScript bodies. The [baseline](pairs-baseline.json) and [structured call build](pairs-calls.json) each ran only one, missing the documented rounding change on the tested inputs. From app/ use the following two commands, with the same private cache as above.

```bash
node scripts/map-pairs.ts "$cache" fetch
node scripts/map-pairs.ts "$cache" run
```

## Fourth round

[The boundary checks](../../../docs/decisions/0134-boundary-inputs.md) reached 6 of the 18 changed bodies in the [release sample](pairs-boundaries.json), compared with 1 initially. All gains came from Colord. Three observations changed. At 0.49999999999999994 degrees and zero digits the original result was 0 and the updated result was 1. Two other comparisons observed the same transition through HSL and HSV records. Those are related witnesses to the rounding change, not three independent bugs. The values are generated lower-level inputs. They do not prove that a browser, a particular public API or a real caller supplies those inputs. The other two eligible release pairs still lack observations. No pairing earned proof credit.

On the [additional projects after tuning](additional-boundaries.json), 60 of 433 bodies ran, up from 46. The last [five projects](final-selection.json) were named before that work. The selection digest was e8aca33926bf7586ba6fe2f320dfd59e3bd26bbe30b7622e61b1ad3cfd0a2a84. Keep failed connections, including the unavailable mathjs/mathjs address, even if a different URL would work. Three archives were accessible. [Baseline](validation-baseline.json) had 5 of 37 bodies with results, the [previous version](validation-calls.json) had 8 and the [boundary build](validation-boundaries.json) also had 8. All eight came from the same repository. This is a limited transfer result. Use additional or validation as the stage name to reproduce the latest runs.

Across the five groups, 23 of 25 repository addresses supplied usable archives. The baseline had at least one example on 15 projects, and the boundary build on 20. There were 1,002 selected bodies, including tests, shared callbacks and parent functions. 91 had a direct observation originally. The last build reached 198, with 3 specific bounds and 195 example-only operations. 804 had no independent result. Each group was used for development after its first read, so the combined result describes a regression corpus rather than out-of-sample generalization. [Discovery](discovery-boundaries.json), [replication](replication-boundaries.json) and [transfer](transfer-boundaries.json) retain the earlier groups under the same final implementation.

## Separate connection check

After scoring the archive-based cohorts, [two anonymous connection trials](large.json) used the production map entry point. Zag exceeded the archive limit. Its public tree at c778139 listed 2,155 paths and yielded seven operations on the selected files. Four were end-to-end test helpers and three were angle operations. The recovered connection brings access to 24 of the original 25 addresses. It leaves the earlier 1,002-body denominator intact. The separate Ant Design trial at 7a7cd3d used the ordinary bounded archive and returned six operations. It does not independently confirm the size fallback. The unavailable mathjs/mathjs address was retained and never replaced.

[Two more public trials](large-followup.json) exercised the size fallback. Storybook opened at dbfc713 with the first 5,000 paths shown. Material UI initially exceeded the 8 MB tree budget. A subsequent partial tree selection opened 517 paths at be2fff4. Both were rechecked after prioritizing likely application directories over examples and tooling. The last six selected files gave three observations for Storybook, one for Material UI and three for Zag. The seven earlier observations in Zag included four test helpers, which are absent from the new selection. This is a changed file selection, not a gain in per-function coverage. It is separate from the original locked cohort.

The public review page also ran the exact before/after code of [Colord PR 199](https://github.com/omgovich/colord/pull/199). It returned tested differences for three implementation functions and 91 unchecked test-file bodies. One calculation had 60 unrepresentable results among 256 generated calls. The review remains incomplete. Neither this live PR nor the additional connection trials are part of the frozen comparison.

Of 804 bodies without independent examples in the original 1,002-body regression corpus, 523 still needed a surrounding object or callback and 133 required a specific input fixture. A path-based exclusion of likely tests, examples and build tools yields 195 directly observed bodies out of 767, up from 88. That descriptive slice does not change the primary denominator. A direct operation-name question had evidence for 187 entries, up from 73. No comprehension, absolute accuracy or repeat-use figure was measured.
