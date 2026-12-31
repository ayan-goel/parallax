# Published inputs for the ten fresh pairs

[Examples](examples.json) adds input provenance to the
[frozen sample](../README.md). No upstream code was executed during
collection. Expected values record published assertions or clearly marked
hypotheses. They do not represent observed before/after results. The
selection covers specific branches and controls, never a complete test suite.

| Evidence | Cases | How to read it |
| --- | ---: | --- |
| `added-test` | 3 | An assertion added by the selected PR. Replay its input against both original versions. |
| `test` | 23 | An existing assertion used as a control. |
| `issue` | 3 | Published reproduction details. Some options, rows or rendering context remain unspecified. |
| `example` | 2 | Published setup without a regression assertion. A null expectation means unspecified. |
| `derived` | 5 | A proposed input inferred from a reported symptom or nearby test. No upstream-test credit. |

Each record has both SHAs, the operation, setup needs, a comparison and a
list of examples. Test links pin the merge revision and line range. The
three new tests appear in Radashi #337 and Recharts #3293 and #3328.
Issue and PR links provide context and may change independently. Descriptors
in `args` are inert data. For instance, `localDate` denotes constructing a
local Date, `computedOffsetMs` denotes a computed reference relative to a
frozen clock, and `asyncThrow` denotes an async callback which should never
be called. Keep such values distinct from plain input objects. Expressions
and links in this catalog must never be evaluated as code.

## Replay boundaries

- **Radashi** #337 adds [empty work](https://github.com/radashi-org/radashi/blob/f16445d22b0374ad9fe86cf66f491bfe315b4650/tests/async/parallel.test.ts#L138-L143).
  The other two checks require timers. The concurrent check tracks callback
  starts, sleeps 10 ms per item and advances virtual time by 50 ms. A
  synchronous callback cannot stand in for that schedule. For #383, consume
  the [generator](https://github.com/radashi-org/radashi/blob/78fd13536539144c8fdc93e5d1dfb32b0fd8e73e/tests/number/range.test.ts#L4-L27)
  and compare the complete sequence. Passing an object as a constant uses
  the same reference four times, though JSON records only structural values.
- **TanStack Table** #4791 has a public example using `makeData(100, 5, 3)`
  but no focused off-page test. A table double can supply two row models
  exposing `flatRows` with per-row `getCanExpand()`. This narrows the scope
  to the feature method. For #5049, the [issue](https://github.com/TanStack/table/issues/4768)
  supplies the filter and option missing in the React example. The generator
  uses Faker. Store one dataset across both revisions. For the reduced
  example, wrap the first names as row originals, assign the given IDs and
  sequential indices, use depth zero and no children. An empty feature list
  excludes plugin behavior. Checking the utility alone does not verify the
  count displayed by React.
- **VueUse** #3001 reports unsupported Y and YYY tokens. Its ordinary date
  tests supply a control date. Pairing it with the reported tokens is a
  derived check. The Sunday example separately asks whether a valid numeric
  zero is preserved. For #3068, freeze the same time for the clock and
  reference and read the computed return value. Testing only the lower-level
  formatter would skip the modified expression.
- **Recharts and Mantine** need a React DOM environment to establish
  visible behavior. The random domain in #3293 uses two rounded draws,
  which can include zero. Save both draws for replay. #3328 counts actual
  X-axis tick nodes. Mantine's spacing and direction issues do not specify a
  complete render. An assertion on component props or a style object alone
  does not establish rendered spacing or orientation.

## Get the data

Run from the repository root after reading the [original cache instructions](../README.md).
Use a new cache or the original source cache. This supplement adds files for
the same 20 revision directories without modifying a selected file. It
checks the original pair identities, test references and file digests.

```bash
cache="$(mktemp -d)"
python3 -B benchmarks/rulebook/fresh/fixtures/supplement.py --fetch "$cache"
python3 -B benchmarks/rulebook/fresh/fixtures/supplement.py "$cache"
```

The first command with `--fetch` only retrieves pinned public source as data.
The offline check expects 146 files at `<cache>/<sha>/<path>`. All original
downloads matched their Git blob IDs. [Digests](sha256.json) bind the two
snapshots of each test, example, document or helper. No package installation
or build is needed. This is an explicit supplement to the frozen depth budget.
Keep supplemental dependencies separate when reporting original coverage.

Additional source includes Radashi's number, type, array and async helpers
(including `src/typed/isFunction.ts` and `src/async/AggregateError.ts`), the
remaining TanStack table-core TypeScript modules, VueUse shared helpers and
the configurable browser defaults, and selected Recharts and Mantine
siblings. Resolve package self-references explicitly and record any mocks.
External packages, browser APIs and framework runtimes are not bundled.
