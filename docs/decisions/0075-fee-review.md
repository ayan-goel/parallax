# 0075 · Tie together the local review workflow

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#reference-case)

The separate [Git checks](0030-git-revisions.md), [policy review](0072-git-policy.md), [source advice](0068-rust-advice-replay.md) and [history](0043-source-history.md) could all pass on different inputs. Add an offline [walkthrough](../fee-review.md) that checks their identities and outcomes together. Keep the example domain-specific and outside the core verifier.

Use the release CLI and Python standard library. Pin one local HEAD and select fixed regular fixture paths in a trusted checkout. Disable lazy Git fetching and replacement objects. Use existing committed examples instead of making new commits or installing a provider. Preserve the distinction between proposed and approved policy, the proposed in-memory edit and actual corrected bytes, and diagnostic and release exits. Do not require two independent solver runs to choose identical payments. Retain evidence only in a new private directory when explicitly requested.

This exercises a synthetic sequence under one commit. It cannot establish Git ancestry, independent reviewer identities or performance. The existing CLI contracts, dependencies and benchmark denominators do not change. No migration.

Run `python3 -B -m unittest discover -s tools` and both walkthrough modes. Check that a missing claim, changed identity, unexplained outcome or gap in the timeline fails the demonstration. Confirm that an existing destination is not overwritten and replay the retained snapshots separately.
