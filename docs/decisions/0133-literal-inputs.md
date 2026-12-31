# 0133 · Replay structured arguments found in repository tests

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

The third first-map group improved proof reach but gained no examples. A finance library had documented nested exchange-rate inputs in a root test file. Guessing object values could produce irrelevant rates. Running an upstream package, framework and test suite would require a different execution environment.

## Decisions

Pick up a root test module within the existing nearby-test budget. In the base only, read literal argument trees, prior const bindings and simple constructor uses. Do not import test files or evaluate expressions to generate values. Ignore computed data, spread, accessors, unknown bindings and unresolved parameters. An example is a reconstructed call using data found in tests. Matching names, inputs, unobserved mutations of a test constant or omitted setup do not establish execution of the repository test or its assertion. [Earlier test-input research](0124-language-adapters.md) motivates preserving concrete inputs and keeping assertion authority separate.

Limit the search to four short test sources, 128 calls per file, six candidate call shapes, 32 literal rows per shape, six levels and eight primitive leaves per input. Prefer frequent shapes and show the exact probe. Do not displace an owner-specified probe. An isolated call must enter the operation and agree with uninstrumented execution on the same input. A rule pins that setup. A new price or caller should be checked against the same stored observation.

Observe a bounded plain record of up to twelve own enumerable primitive data fields as a single result. Inspect property descriptors in the guest and validate the serialized shape on the host. Do not invoke accessors. Reject nested output objects, nonfinite numeric fields, signed zero and unsupported shapes. Keep tagged records distinct from errors, including a record whose field is named threw. This does not model object identity, mutation or property descriptors as output semantics.

A question specifying a number, source and target matches exactly one recorded call with those values. Include all other inputs with the answer. Ambiguity, different qualifiers or missing rates never imply a live quote or a new calculation. No model proof follows from these examples.

## Compatibility and validation

Older rules keep their original observation and fixture. No Rust model changes. An old reader without record support cannot replay new record-valued observations. Run the record-call tests and replay [the fixed snapshots](../../benchmarks/rulebook/maps/README.md). Include unknown and edited rates, rejected unsupported calls, fixture identity, a getter and an ambiguous quote.
