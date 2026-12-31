# Fresh repository sample · 2026-12-30

## Selection recorded before search

New projects only. No use of the prior pilot or its reserve list. Search
GitHub merged pull requests between 2023-01-01 and 2025-12-31, in this
order, taking at most two eligible changes from each project until ten.
Use the first 50 hits per title term by ascending creation time, union
within a project, deduplicate and sort by increasing PR number.

| Project | Title terms searched separately |
| --- | --- |
| radashi-org/radashi | round, sort, range, sum |
| TanStack/table | pagination, sorting, filter |
| recharts/recharts | ticks, scale, domain |
| vueuse/vueuse | useTimeAgo, useDateFormat, useCounter |
| mantinedev/mantine | pagination, NumberInput, clamp |
| angular/angular | DecimalPipe, CurrencyPipe, DatePipe |
| Effect-TS/effect | round, range, clamp |

Include benign fixes, refactors or intentional behavior changes to existing
numeric, display, sequence or ordering behavior that modify a TypeScript
implementation. Exclude docs, dependencies, release-only PRs, new APIs,
type-only changes, tests only, migrations, translations, generated artifacts
only, security-related topics and changes lacking a behavior description
or illustrative test. Screen via PR title, body and changed files. No
screening by function shape, dependency count, analyzer or source size.
Include all changed TypeScript source in selected changes. Preserve gaps
for changed paths absent on one side, unsupported syntax or unavailable
files. No source execution or matching during sample selection.

## Frozen inputs

[Cases](cases.json) contains 10 pairs across the first five projects. It was
written before analysis with SHA-256
`d8535b1def85be87cdf77cb61b75f5ba987264eb6e3e980fef461eee854eef54`.
This was an internal registration without an external timestamp. The
selection section above, ending in a single newline, had SHA-256
`74eb76b23cce4bf69d84d4240f356066bc3bf8a101c87d1e812d13c77d52422a`.

Use GitHub REST `GET /search/issues` with
`q=repo:<owner/name> is:pr is:merged in:title <term> merged:2023-01-01..2025-12-31`,
`sort=created`, `order=asc`, `per_page=50`. No selected project's term
reached the 50-hit limit. The first two Radashi hits added a new operation
and refined a type. TanStack's example changes did not qualify. Recharts
#3103 added a new public property. VueUse's first hit was documentation.
Mantine demo and documentation changes did not qualify. Existing display
behavior includes spacing and directionality. Title descriptions counted
where a PR lacked detailed prose. No quota for difficulty or finance
applied. This sample does not estimate coverage of arbitrary repositories.

For each selected PR, `head` is the merge SHA from
`/repos/<owner/name>/pulls/<pr>`. The `base` is its first parent from
`/repos/<owner/name>/commits/<head>?per_page=100`. No commit reached the
100-file limit. Use the merge's changed paths including files absent on one
side. [File classifications](files.json) retain titles, dates, status and
every exclusion. Count case-sensitive `.ts`, `.tsx`, `.mts`, `.mtsx`, `.cts`
and `.ctsx`. Exclude `.d.ts`, `.d.mts`, `.d.cts`, names with `.test` or
`.spec` immediately before the extension and files under `test`, `tests`,
`__tests__`, `__mocks__`, `fixtures` or `__fixtures__` directories.

- **15 changed source paths** across the ten pairs. Fourteen were modified.
  Mantine #3809 added `PaginationEdges.styles.tsx`. There is no base
  implementation for that file. Keep the addition visible.
- **Three excluded tests** were Radashi #337 `tests/async/parallel.test.ts`,
  Recharts #3293 `test/cartesian/YAxis.spec.tsx` and Recharts #3328
  `test/cartesian/XAxis.spec.tsx`. No other changed files were omitted.
- [Cache metadata](cache.json) records 29 available source snapshots and
  266 dependency snapshots at the corresponding revisions, with SHA-256
  digests. All 295 downloads also matched the Git blob IDs from the recursive
  GitHub trees during collection. Each revision's `absent` array records
  intentionally missing files.

## Reproduce the source cache

From the repository root using Python 3.12 and the standard library, choose a
new private directory. The first invocation downloads public source bytes.
The second checks the frozen data offline. Neither runs upstream code.

```bash
cache="$(mktemp -d)"
python3 -B benchmarks/rulebook/fresh/fetch.py --fetch "$cache"
python3 -B benchmarks/rulebook/fresh/fetch.py "$cache"
```

Read `<cache>/<base or head>/<path>`. A clean repeat verified 295 files
and one expected absence. Use only `cases.json` paths in the changed-file
denominator. Neither tests nor dependency-only files are changed targets.

Dependency collection followed two levels of quoted relative module names
in imports, re-exports, dynamic imports and require calls, including type
references. It matched paths in each revision's tree, trying a direct file
or directory index for each of `.ts`, `.tsx`, `.mts`, `.cts` in order.
This lexical search can miss computed names and find references in comments.
No detected relative reference was unresolved within two levels.
`beyondDepth` counts distinct additional targets per revision outside
the cache. There were 58 across revisions. `external` lists bare imports,
including Radashi's package self-reference and VueUse's workspace alias.
No package resolution, installation, upstream builds, tests or production
behavior claims are part of source collection.

## Comparison results and limits

All five repositories supplied the pinned source data for 10 historical PRs. This measures access to code. It is not five installations or five successful project builds. The inventory compares exact source texts of named functions and nested callbacks, pairing names within a lexical scope by occurrence. This can count an edited callback and its enclosing function separately. A rename or a reordered anonymous callback may be ambiguous. Count additions and removals even without a counterpart. Retain path gaps for four files with no body difference.

| Replay approach | Proven | Tested | Not checked |
| --- | ---: | ---: | ---: |
| Scalar-only initial attempt | 0 | 0 | 24 |
| Declaration isolation, without supplemental data | 0 | 1 | 23 |
| Test seeds and local exports on supplemental files | 0 | 3 | 21 |
| Parent replay with shared callback tracing | 0 | 4 | 20 |
| Method fixtures generated from collection calls | 0 | 6 | 18 |
| [Automatic including list predicates](automatic.json) | 0 | 8 | 16 |
| Manually supplied probes before tracing and chart fixtures | 0 | 12 | 12 |
| [With explicit projection probes](assisted.json) | 0 | 21 | 3 |

Intermediate counts are development observations. The two linked reports are replayable from the current code. Keep the [146 supplemental files](fixtures/README.md) separate from the original 295. From app/ run the following with those verified cache directories. These commands never download code.

```bash
node scripts/coverage.ts "$cache" "$supplement" automatic
node scripts/coverage.ts "$cache" "$supplement" assisted
```

The automatic run uses generic generation plus nearby tests and local package exports by filename where available. It ran on 5 PRs across three projects with five distinct observations. Inferred doubles for collection sources exercise hypothetical inputs and do not establish their production reachability. It tried a range generator, parallel execution with an empty worklist and a substitute identity callback, and an isolated date formatter. The supplemented snapshot has greater depth than an ordinary link may supply. The inputs and strategies were developed after seeing the sample. It is no longer a blind test.

The assisted run exercised 21 changed bodies across ten PRs in five projects with 11 distinct observations. It uses [explicit probes](../../../app/scripts/scenarios.ts), some with test doubles. Evidence includes thrown versus returned results for empty work, whether off-page rows can expand, the number of matching flat rows and the spacing passed to a shallow component. The two revisions must agree between instrumented and uninstrumented runs, with entry into the selected body on each side. Several nested calls share the same end-result assertion. A traced invocation alone is not a separately verified guarantee. The shallow JSX probes compare properties, not rendered pixels or full browser behavior. The fixed clock and synchronous computed mock exclude reactive scheduling.

The three remaining unpaired declarations have no old body. Chart probes use isolated declarations and controlled collaborators to compare data reads and default-domain handling. This does not establish that the rendered ticks or layouts match. The mixed projections include shared callbacks, and the analysis credits common execution only when both revisions reached the body on the same input. Four additional source files had no mapped function-body change. Changes to module initialization, data flow outside the observed projection and production effects remain unmeasured. This cohort demonstrates a real access problem. It does not establish the business value of the rulebook, the independence of the fixture design, the quality of every grouping or the completeness of any project.
