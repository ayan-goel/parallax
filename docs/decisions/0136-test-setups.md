# 0136 · Replay the setup leading to a test observation

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

Type declarations cannot supply a ledger's history or a caller's callback. A field-only generator also misses real matrices of currencies and rounding modes. Extend [literal inputs](0133-literal-inputs.md) by extracting a small setup from a test in the base snapshot. Keep the expression evaluated on the actual side of the assertion. Never derive the observed value from the expected side.

## Scope and alternatives

[Carving and replaying differential tests](https://doi.org/10.1109/TSE.2008.103) motivates replaying just enough context to exercise an operation. [SynTest-JavaScript](https://www.computer.org/csdl/proceedings-article/sbft/2024/056200a021/20LDqhysMWk) and [LambdaTester](https://software-lab.org/publications/oopsla2018_LambdaTester.pdf) inform sequence and callback handling. We implement a restricted extraction from source and measure actual entry. We do not import whole test frameworks in the service.

Use original local module imports, a straight-line test prefix, simple reset blocks, callbacks, and referenced cells from bounded for-of tables. Run the setup in its own virtual module in the existing QuickJS guest. It has no host bindings. Keep the test's projection, path, line and step identity in the scenario. Reproduce the observation in a new runtime, instrument the selected implementation and require agreement with the uninstrumented output, in both call orders. Leave an exception during setup, a skipped body or a broken binding unchecked. A later change must still reach the same operation at the selected step. Unsupported setup, dynamic imports, remote services, arbitrary fixtures and unknown callbacks earn no evidence. Never claim the complete upstream test passed from this projection.

To bound extraction, inspect at most twelve nearby test files and 128,000 characters in total. Load at most ten more relative imports from the supplied snapshot. Cap the case path at ten groups, five rows each, with at most twelve setup statements per test. The existing generated grid, WASM memory, worker timeout and output limits still apply. Only the independent case budget can reach a later operation when the generated grid budget is exhausted. Manual rules and reviewed scenarios take precedence over discovery.

A repeated observation may enter multiple helpers. Keep these names visible and indicate shared evidence. A test observation is an example of that *sequence*, not an independent postcondition of each helper. Label it tested only. The measured direct count discounts operations supported solely by a shared expression.

## Compatibility and validation

No Rust contract or prior approval changes. Rebuild snapshots for additional examples. Test setup rules retain the exact probe and case identity. Run the case tests, compare the [reserved repositories](../../benchmarks/rulebook/state/README.md) on immutable source and check manually that the UI reproduces the listed inputs. Test missing hooks, skipped calls, changed outcomes despite identical setup, an incorrect expected value, inaccessible code and exact integers. A separate local dependency worker is described in [0137](0137-native-cases.md).
