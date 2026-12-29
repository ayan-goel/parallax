# Development

Use the pinned Rust 1.88 toolchain. Run these checks from the root after each coherent change.

```bash
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo check --locked --workspace --all-targets --all-features
cargo build --locked --release --workspace
```

Install Z3 on PATH before testing. Local acceptance used 4.15.4. CI uses Ubuntu's z3 package. Run `cargo run --locked --bin vergil -- doctor` to check the installed build. Keep routine tests independent of credentials and use synthetic fixtures for any authorized live checks. Never commit local financial data, model transcripts or recovery files.

[AGENTS.md](../AGENTS.md) covers source organization and change control. Reconcile the [spec](../SPEC.md), decision register and guides, then file a private task note under `notes/`.
