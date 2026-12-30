# 0103 · Review a committed state policy pair

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#4-evidence-and-release-policy)

## Context and decision

[Committed impact](0098-git-impact.md) fixes the base specification and invariant. A proposed change to either policy file needs its own review. Copying files manually can mix one revision's requirement with another revision's invariant.

Use the existing Git object reader to [select both policy pairs](../state-review.md#compare-state-policies-from-git) at the resolved commits. Keep each specification with its own state's input and event declarations. Compare the complete expanded manifests and the state definitions using [the original state review](0096-state-review.md). Validate both commits, all four path and blob identities and the wrapper exit before nested replay. Never consult paths from evidence. A changed ref cannot substitute an identical file from another commit.

## Compatibility and tradeoffs

The complete set of Git and system options now selects a dedicated v1 wrapper. Earlier versions rejected this combination. Partial selections remain errors before file access. Existing local state and committed specification-only modes are unchanged. No implicit path discovery, implementation approval, changes to proof stores or new dependencies.

## Validation

Run the documented example and `cargo test --locked -p parallax-cli --test revisions --test state_review --test reviewed_induction`. Test a weakened invariant after a rename, a dropped refund requirement, identical contents at a different commit or path, runner delimiters, an untracked replacement, a missing tool, symbolic replay and tampered Git identities.
