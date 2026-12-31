# 0124 · Route changed operations by evidence quality

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

Start an advisory review even without a repository manifest. Keep a language-neutral [adapter contract](../../app/engine/adapters/contract.ts) for snapshots, operations, comparison inputs, evidence tiers and executable replay. The initial automatic adapter handles TypeScript. Language-specific parsers, generators, bundlers and compiler flags stay behind that boundary. A future adapter must reproduce its own outputs, error and unit mapping over a reviewed domain. No rule may inherit a proof across languages simply because the names match. The existing Rust CLI continues to run standalone.

The narrow proof path translates total Boolean comparisons, nonnegative safe integers and conditional selection into an unapproved Rust-engine equality obligation. It requires the existing CLI, Z3, no contradictory runtime sample, two successful solver queries and fresh replay. The badge scopes proof to the declared model. A tested observation is a separate tier. A third tier explains unavailable mappings, effects or environment. No proof or hosted release authority follows from a successful sample run.

Keep untrusted sources out of Node execution. Validate a closed program or bundle from a supplied snapshot with a virtual resolver. Read explicit static dependencies, use a disposable QuickJS WebAssembly runtime with no filesystem, socket, secret or process bindings, limit execution and compare repeat observations. No untrusted package scripts or native addons. Deployment still needs operating-system isolation, quotas, credential separation and retention review. Hosts may opt in specific public npm names with pinned integrity and supported entry points. Missing dependencies remain visible.

The [fresh experiment](../../benchmarks/rulebook/fresh/README.md) counts nested bodies separately from independent assertions. Keep automatic and scenario-assisted results separate. A [protected test probe](../../app/engine/adapters/scenarios.ts) must reach both implementations and reproduce the same observation without tracing. The application never infers that an unavailable dependency has no effect.

## Research applied

- [DiffGen](https://doi.org/10.1109/ASE.2008.60) motivates using the same input to reveal differences between revisions. [QuickCheck](https://doi.org/10.1145/351240.351266) and [Type test scripts](https://doi.org/10.1145/3133914) motivate deterministic input generation from a declared domain, including boundaries.
- [Pankti](https://arxiv.org/abs/2012.01198) and [TestPilot](https://www.franktip.org/pubs/testpilot2023.pdf) motivate capturing representative calls and using examples as seeds. Here only literal test arguments are read. No production trace collection, model-generated assertion or claim about those papers' measured performance is implied.
- [ExpoSE](https://doi.org/10.1145/3092282.3092295) and [semantic differencing](https://doi.org/10.1145/3639478.3639783) motivate the separate narrower symbolic lane and short summaries linked to witnesses. The product does not implement general symbolic JavaScript execution.
- [Storybook portable stories](https://storybook.js.org/docs/api/portable-stories/portable-stories-vitest) inspired reusable component inputs. A projected JSX property is labeled separately from a visual rendering.

Validate with the adapter tests, the two snapshot runs and the read-only public PR form. This is an addition to decision [0122](0122-typescript-playground.md), with no migration of prior Rust approvals.
