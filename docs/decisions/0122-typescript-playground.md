# 0122 · Start the rulebook with executable TypeScript examples

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

A product owner chose TypeScript first and a working app alongside the [experiment](../rulebook-experiment.md). This changes the sequence proposed in [0121](0121-living-rulebook.md). Preserve the Rust CLI and all its evidence contracts.

A login-free [playground](../../app/README.md) checks exact selected inputs. Use the TypeScript parser and a restricted expression and control-flow allowlist before transpilation. Run JavaScript only in QuickJS WebAssembly with no host callbacks for I/O. Worker memory, runtime and queue budgets limit server load. Compare returns and selected explicit error messages. Enumerate at most 12,000 combinations. Larger selections use deterministic samples and cannot claim full coverage. Public input processing is separate from GitHub authority.

Group exact transitions where practical, otherwise summarize direction and retain each example. Require full Cartesian membership before stating a rectangular region. A decision saves exact expected values for selected inputs only. No automatic generalization, solver proof, arbitrary project execution or implication of completeness outside that scope. First-run decisions are browser-local. Verify with npm test, the production build, desktop and mobile exercises, and the [historical pilot](../../benchmarks/rulebook/README.md).
