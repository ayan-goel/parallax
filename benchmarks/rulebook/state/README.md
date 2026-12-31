# State and dependency holdout

The [fixed groups](groups.json) were selected before reading code or running the new implementation. Five monetary libraries, three financial applications and three state-management libraries have not been used to tune the adapter. Money metadata came from GitHub topic money, TypeScript, at least eight stars, unarchived, ranked by stars. Take the first five new calculation libraries rather than address lists, application clients or payment SDKs. Use three new financial apps and three state libraries as a separate stress test. Deliberate selection, no replacement and no inference about market demand. Do not open any of these groups until an implementation passes its development checks.

Run the old six-file selector once per repository. Keep both the files and every function in the denominator, including unreachable test callbacks. Record access failures and missing source explicitly. A repository with no TypeScript is a gap. No calls to the library owner's services or build tools. Read-only public snapshots and isolated replay of deterministic calculations only.

Measure directly exercised operations separately from setup-only hits. Match file, line, name and observation on a pinned revision. A test-derived value must come from actual calls on original source, never from the expected side of an assertion. A result observed through a public entry point may be shared by multiple functions. Keep one assertion and never count a shared observation as independent. Recheck the scenario on an unchanged revision, then on a synthetic changed operation and an unsupported setup. No downloaded test content is executed by Node on the host. Do not count any of these as proofs.

The first [selection](groups.json) had SHA-256 609a45e0bb53127a0e66dc05acdcaeba640619ddfb2584390c12c0a1a0bece12. After studying the first money results, choose a new [replication cohort](replication.json). From the first 100 GitHub matches for money in the name, TypeScript, at least three stars and unarchived, take four new libraries described as monetary calculations or manipulation, plus the first currency-input library in the same results. Treat the latter as UI. Do not replace missing or hard cases. Count repeated observations of the same test expression separately from independent evidence.

## How to repeat the measurements

Use Node 24 with the trusted Parallax dependencies installed. From app/ create a new private directory. Fetch public archive inputs only, then run the offline capture. Change money to replication, decimals, apps, state or financial for the other cohorts. Each group has a separate pin list. The stored snapshots identify the normalized source collection by SHA-256 and the upstream commit by Git ID. An archive outside the size budget stays an access gap here even when a separate live tree read is available.

```bash
cache="$(mktemp -d)"
node scripts/setup-study.ts money "$cache" fetch
node scripts/setup-study.ts money "$cache" run
```

Each output lists the exact scope, per-body reason, scenario identity and visible test locations. An observation may pass through several methods. Count an operation independently only when it has its own tested outcomes or at least one test expression not shared with another operation. Identify a shared expression by project, test path, line and expression digest. Repeating different cells at the same site does not create multiple distinct assertions. Earlier raw measurements used fewer metadata fields. The summary uses the same counting convention for all groups.

## Separate native dependency checks

[Approved dependency pins](approved-money.json) name the operator-reviewed package versions and JavaScript entries for [Dintero/money](https://github.com/Dintero/money/tree/d1b9f56ae37b7f3d277e3d439f285b55a311f8ef). The portable guest lacks native Intl. This is a local, assisted check and contributes no automatic web score. The independently downloaded packages were checked against the exact pnpm lockfile. A separate native run of the original test source passed 107 tests in an isolated read-only container. That run used only the pinned implementation, test entry, package files and an ES module marker.

Use a trusted local Node 24 image built from app/Dockerfile and a local Git clone containing the pinned commit. From app/ set REPO to that clone and IMAGE_ID to the full immutable local image ID. These two invocations use the external cache directory below. The first downloads the reviewed package archives. The second runs offline. Exit 2 is expected because many operations remain unchecked.

```bash
pins="$PWD/../benchmarks/rulebook/state/approved-money.json"
cache="$(mktemp -d)"
base=d1b9f56ae37b7f3d277e3d439f285b55a311f8ef
node scripts/native-cases.ts --repo "$REPO" --base "$base" --path src/index.ts --pins "$pins" --cache "$cache" --image "$IMAGE_ID" --prepare
node scripts/native-cases.ts --repo "$REPO" --base "$base" --head "$base" --path src/index.ts --pins "$pins" --cache "$cache" --image "$IMAGE_ID"
```

[The native same-revision comparison](native-money.json) recovered 23 observable cases on ten methods and produced no differences. These include 0.1 plus 0.2 formatted as 0.30 and a price of 0.0005 multiplied by 30 formatted as 0.02. A separate read of [evert/bigint-money](https://github.com/evert/bigint-money/tree/de188f43a2f48338edc09d555807a6f9af9b397b) required no external package pack. The [native run](native-bigint.json) matched the exact test paths, lines and values for all 40 outcomes from the eight methods exercised in src/money.ts. Neither check establishes the behavior of all inputs.

## Holdout ledger

For each row the first run used the implementation before inspecting that group. Later changes used those projects for development. The final column is a regression result, not a fresh holdout. Count an operation once and discount observations supported solely by the same test expression as another operation. The first table counter also discounted distinct rows within a *single* function. That reporting error was corrected by grouping owners by source and operation. It changes the table count for bigint-money, not its raw observations. Each denominator includes helper and test bodies on the same selected paths, including missing operations. It excludes entire projects where no source could be fetched.

| Group | Bodies | Baseline | First run | After development |
|---|---:|---:|---:|---:|
| [Money](money-pins.json) | 327 | [31](money-baseline.json) | [35](money-setup.json) | [54](money-final.json) |
| [Replication](replication-pins.json) | 237 | [31](replication-baseline.json) | [33](replication-facade.json) | [43](replication-final.json) |
| [Decimal libraries](decimals-pins.json) | 364 | [37](decimals-baseline.json) | [38](decimals-tables.json) | [44](decimals-final.json) |
| [Financial calculations](financial-pins.json) | 132 | [55](financial-baseline.json) | [59](financial-final.json) | [59](financial-final.json) |
| [State libraries](state-pins.json) | 87 | [12](state-baseline.json) | [12](state-tables.json) | [12](state-final.json) |
| [Financial apps](apps-pins.json) | 131 | [11](apps-baseline.json) | [11](apps-tables.json) | [11](apps-final.json) |

The four calculation-oriented groups gained 11 independently observed operations on first use, from 154 to 165 among 1,060 bodies. On the final code they reached 200. The other two groups were unchanged, with one financial app over the archive cap. One pre-existing bound was already supported. No new formal proof came from a test. The first replay approach transferred modestly. In particular, many stateful apps still need project dependencies or environment-specific setup.

The [decimal group](decimals.json) combined new decimal libraries and a currency input control, selected by GitHub name and TypeScript language. The [financial group](financial.json) selected previously unused calculation libraries from TypeScript repositories describing financial calculations. Selection digests were 00e6bfc085ebe8e12a51be3cc012839407cec3fc17508ed4caebffc3174dd740 for replication, 07f2cfc451bccef908a386ab40ee2b8523de9b8c110abe18c8e31dc6fea6fbee for decimals and 2e33622ed0bc761448cbdb2169a21ec7412b6eeba94f1a8f6c2e76853a0de3e2 for financial. All selections were internal without external timestamps.

In Chrome the fourth case of Money.toFixed on evert/bigint-money was saved as a private expectation for 2.5 rounded to zero places. The exported rule matched the unchanged pinned checkout. A synthetic negative-control copy expecting 3 failed and observed 2. Neither step changed upstream code. The separate Docker comparison confirmed the 40 matching values described above.

## New file-discovery experiment

[The next two groups](indexing.json) were chosen by public metadata before reading their code. Eight financial applications and calculators from GitHub description searches for personal finance, financial math and mortgage (TypeScript, two or more stars, size below 30,000 KB), and four well-known state libraries. No prior code or test inspection. Keep inaccessible repositories and projects without tests. The other groups above became development data.

The question is whether anchoring discovery to the repository's own examples can provide meaningful observations outside the first six selected files. Hold the initial map fixed. Compare one more bounded selection of up to six source files suggested by test references against both the earlier adapter and the new setup adapter on those same paths. Also compare an equally sized continuation in repository path order. Count rewrites of the same test once. Never treat a file reference as a tested operation. Preserve per-project files, counts, explanations and actual observation totals. These are diagnostic samples. Public snapshots only and no upstream project installation.

The [selection](indexing.json) digest before source capture was 65cacccc78cb7715f0f8b919aab78f261768ef38434bff2bea57e88540c022e2. All twelve sources opened. The [eight financial apps](financeApps-index.json) added ten independent observations across 15 suggested files, compared with one across 15 files in path order. Only four projects had additional suggestions. The [four state projects](stores-index.json) added six across 24 suggested files versus three across 24 path-order files. The overall selection found 16 compared with 4. It also selected more code, 471 bodies compared with 219. No match between a source file and a test counts until an operation executes.

The [prior finance adapter](financeApps-prior.json) recovered nine of the same ten and the [prior state adapter](stores-prior.json) recovered all six. The main effect was selecting better files. One new operation on the extra paths used the recorded setup. On the first six files per project the new adapter observed 87 compared with 82 before. The patterns are more useful in well-tested libraries than across full stateful applications. This experiment cannot establish that 16 examples are valuable to 12 different teams.

To reproduce the new adapter in app/ use the same cache path as above. Replace financeApps with stores for the state sample. The earlier adapter was run at the baseline commit using the same pinned inputs, measurement scripts and additional source paths.

```bash
node scripts/setup-study.ts financeApps "$cache" fetch
node scripts/index-study.ts financeApps "$cache" new
```
