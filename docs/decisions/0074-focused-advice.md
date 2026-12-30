# 0074 · Filter Rust suggestions at a compiled violation

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#agent-workflow)

## Context and decision

An agent can spend a request suggesting a change in an unselected branch. A single operator edit cannot affect a skipped comparison's own reachability in the restricted, side-effect-free grammar. Even when the comparison runs, flipping it may select two branches with the same result.

Add opt-in `advise-rust --focus-witness` for an existing session or a direct Codex request. After the ordinary complete source check, use [point inspection](0073-inspection-inputs.md) at the selected target's compiled violation. Require the interpreted and compiled candidate values to agree. Keep all comparison indices stable. Exclude skipped sites and operations that preserve the same truth value or exceed the edited source size limit. All operators that flip one comparison produce the same Boolean on this assignment. Lower one representative change per reached site. Use the frozen specification, observed baseline output and edited candidate calculation to check the selected claim at that input. Preserve only options with an active guard and true assertion.

Skip requesting an agent when no supported option survives. Include the Boolean or skipped result and possible operators for each site in the focused request. Reject suggestions outside those options before making an edit. An eligible suggestion must still undergo the original complete comparison and compiled replay. Checking one point never grants proof credit.

## Tradeoffs and compatibility

Keep ordinary [Rust advice](0058-rust-advice.md), sessions and existing recordings unchanged. A focused prompt gets a different task identity, bound to the same inputs plus its derived data. This costs local parsing and evaluation and takes room within the 16 KiB request budget. No additional source files, witnesses or provider credentials are transmitted. The mode is unavailable for `--recorded` and `--audit`. A complete saved suggestion can still undergo [ordinary audit](0068-rust-advice-replay.md), which cannot authenticate how it was selected. No new dependency, report format or release authority.

## Validation

Run the [walkthrough](../rust-advice.md#focus-the-advisor-on-a-compiled-example) and `cargo test --locked -p parallax-cli --test focused_advice --test rust_advice --test rust_advice_transport --test rust_advice_audit`. Check skipped and false comparisons, unchanged truth, identical branches, no login when impossible, stable indices, invalid suggestions, a working edit and an edit passing only the sample. Use subprocess doubles for direct requests.
