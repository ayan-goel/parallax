# 0018 · Delegate requirement review

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#approval)

The project owner delegates judgment on new requirements to agents. A mandatory human sign-off would block autonomous work. Automatic acceptance by the author would allow the proposed implementation to define success.

An independent agent may compare the exact proposed claims against the requested behavior, check assumptions, guard coverage, rejection cases and boundaries, and approve or return them for revision. Document the scope and rationale. Leave unresolved requirements visible and unapproved. A later edit needs fresh review under [0013](0013-review.md). Reviewers can share blind spots, so keep independent examples and negative tests.

This changes the repository workflow. The CLI's optional prose review remains advisory. No model output is parsed as an authorization. Existing manifests, baseline checks and strict release policy remain unchanged. The verifier still trusts the supplied approval flags and cannot authenticate the reviewer. Run `cargo test --locked -p parallax-cli --test review` to check that copied approval cannot bypass a protected baseline.

[Decision 0028](0028-approval-records.md) defines an optional record of this review. Identity authentication remains external.
