# 0138 · Follow test imports to the next operations

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

A small first map often opens utilities instead of the calculations and state transitions that people use. Keep the first six paths comparable. Let a reader request a separate batch of up to six source files suggested by tests. Show the link, the already inspected paths, the updated count and the open gaps. No element of the index itself is runtime evidence.

## Decisions and limits

For an anonymous source archive, use relative test imports, one level of named file re-exports and unique basename matches. For a path-only tree, use filenames. Prefer actual imports. Limit synchronous preprocessing to 400 test candidates, 3 million characters and 24 imported paths per test. Exclude previously checked paths. Classification by path is a heuristic. Some test files exercise utilities, use aliases or import the whole application.

Bind each additional batch to the saved map time and source revision and reject stale responses. Never accept client-selected test code. On refresh prioritize files with active rules and retain the original scenario when a test changes or disappears. The six-file initial budget still applies. If a file or test environment is missing, show missing evidence. The saved case is independent of current tests. Its current output is not evidence that a removed test is still part of a project.

For a primitive record result, name returned fields, show exact values and allow a narrowly phrased lookup with one numeric input. Require exactly one recorded row to select an expectation. If a target matches two to five observations of the same operation and every setup can be selected unambiguously by its numeric inputs, display all the alternatives and let the reader choose. A duplicate setup, unsupported qualifier, changed sign or missing amount yields no answer. Show inputs and outputs separately and protect the full recorded result when writing a rule. A value in a test setup is not necessarily a public API return value.

## Compatibility and validation

Existing snapshots and rule exports remain readable. Refresh older maps to obtain suggestions. Run discovery and record-answer tests. Cover a stale revision, deleted test, drift in the protected operation and an ambiguous question. See the [holdout and control](../../benchmarks/rulebook/state/README.md). A larger selection and a better estimator are independent effects. Do not combine the expanded denominator with a six-file result or call a path-order control random.
