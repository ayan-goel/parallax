# Vergil

**Formal verification for financial infrastructure.**

An enterprise merchant receives a lower fee once its prior monthly volume **exceeds** $1 million. A developer writes `>=`. At exactly $1 million, a $100 transaction now costs $2.50 instead of $2.90. Vergil's goal is to find that discrepancy, show a reproducible input and establish which approved rules hold everywhere else.

Milestone 0 includes a strict verdict evaluator, Z3 self-check and optional Codex reviewer. The engine now checks [typed financial models](docs/model-format.md) with Z3 and replays witnesses in checked Rust. The CLI for these checks is in progress. The previous smart-contract project has been retired.

```bash
cargo test --locked --workspace
cargo run --locked --bin vergil -- doctor
```

Use Rust 1.88 and Z3 on PATH. For an optional draft of ambiguities and boundary examples, run `cargo run --locked --bin vergil -- review examples/fees/rule.txt`. This sends the selected text to Codex and consumes ChatGPT usage. It cannot approve a requirement.

Start with [the specification](SPEC.md), [engineering guide](docs/README.md), and [contribution rules](AGENTS.md).

[Apache-2.0](LICENSE-APACHE)
