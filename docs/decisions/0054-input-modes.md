# 0054 · Reject ambiguous CLI inputs and positional agent replies

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#agent-workflow)

The CLI accepted `draft --retain-ids` with recorded replies or a direct provider, then skipped retention. A model archive including a stray Rust candidate reached a panic. In both cases Clap could waive a dependency when the required argument conflicted with the selected mode.

Make those conflicts explicit. Reject invalid combinations with exit 2 before reading any file, publishing a snapshot or starting Codex. Keep ID retention specific to [session drafting](0036-agent-session.md). Automatically extending it to direct calls would change the selected prompt and send additional data. The [archive](0043-source-history.md) still takes exactly one model or a complete Rust pair.

Serde also accepts arrays for named structures. That allowed a positional critique to pass validation and made nested model fields depend on Rust declaration order. Decode each raw response into its typed representation first so duplicate fields are visible. Compare all supplied fields recursively to their serialized shape. This preserves optional defaults, expression operands and citation ranges. Reject positional records in the outer provider envelope, suggestion sets, advice, proposals and prior ID inputs. Keep raw values out of parse diagnostics.

Valid named documents, request filenames, dependencies and output versions stay unchanged. Rewrite positional records with named fields. Include `--session DIR` for retention. Run `cargo test --locked -p parallax-agents` and `cargo test --locked -p parallax-cli --test session --test source_history` for named fields, preserved defaults, incompatible flags, redacted errors and synthetic provider sessions.
