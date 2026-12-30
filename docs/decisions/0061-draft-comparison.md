# 0061 · Compare the meaning of successive agent drafts

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#agent-workflow)

## Context and decision

[Session drafting](0036-agent-session.md) can retain an ID while moving a guard and both examples. Each new example might still pass validation. Extracting the two specifications for manual review loses citation, assumption and example differences. Automatically starting a solver in every session would change the offline drafting contract.

Add a separate local [draft comparison](../agents.md#compare-two-drafts). Require each raw proposal and its own context. Check both with the ordinary draft validator before any queries. Preserve their exact digests and compare their typed specifications using [baseline review](0013-review.md). This checks the old obligations against the new ones, with arbitrary shared observations. Neither side is approved. The nested review identifies compact reserialized specifications, so its digests can differ from those of separately formatted manifests.

Pair annotations by ID in review order, including deleted IDs. Show the two records and changed fields. For an unchanged line range, compare the two cited passages by lines without emitting context text. Flag any change to the full context bytes separately. This conservative signal can include formatting edits. The tool cannot check whether a passage supports an assumption, whether different words convey the same intent or who wrote a proposal.

## Compatibility and validation

JSON target `draft_comparison` v1 has no release authority. No existing command, task identity, file format, dependency or approval policy changes. Ignore JSON formatting, documented defaults and claim or annotation reordering. Require review for all other typed changes, including definition edits outside the current claims. Keep unresolved checks and infrastructure failures distinct. A fresh review still applies even when no changes are found.

Run `cargo test --locked -p parallax-cli --test draft_comparison --test session --test review`. Exercise a lost threshold, a weaker assertion, annotation-only edits, changed context, renamed claims, invalid examples on either side, reordering, incompatible scope, exhausted budget and unavailable solver. Run the worked example against the release binary.
