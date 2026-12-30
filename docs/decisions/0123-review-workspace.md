# 0123 · Review one pinned revision at a time

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

A local simulated PR should exercise the same review transitions as a future GitHub installation. Persist a versioned, per-project snapshot and decision timeline on SQLite. A stale version or changed commit cannot record an approval. The hosted path requires independent maintainer access and the same protected base. The sample uses an isolated session. Never promote playground decisions to a repository.

A bug decision protects the old observation immediately. Intended changes remain pending until the reviewed source and expected outcomes agree at merge. Require an explicit reason to retire a rule. Preserve superseded decisions. Run trusted webhook handling outside the sandbox. The [setup guide](../../app/README.md) lists required permissions. There is no release authority or automatic merge. A single writer with durable local storage is an initial deployment constraint. No historical Rust evidence migration.

Validate the shipping example through the browser, check independent reviewer rejection, stale writes, conflicts and later regression, plus mocked authentication and webhook flows. Live installation remains separate.
