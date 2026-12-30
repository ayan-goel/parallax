# 0046 · Reconcile simultaneous cold checks

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#local-proof-store-coordination)

## Problem

Two processes can both miss the same proof before starting their solver queries. With [the original store coordination](0026-store-coordination.md) an infeasible guard could complete first, followed by a successful proof for the same obligation and solver. Only the proof was published. Reversing the order left the contradiction undetected as well. A second unlocked lookup still permits a race. Holding the directory lock across solver calls would serialize unrelated obligations.

## Decision

Keep the [v1 proof format](0014-local-reuse.md) and key. An approved requirement can also produce a **non-reusable observation** in the same bounded, checksummed envelope. Payload version 1 records `fact` (`infeasible` or `violation`) and the original specification and model digests. The first means an unsatisfiable feasibility query. The second means a satisfiable violation query after a feasible guard, or a concrete failure identified during feasibility replay. This records a reason to reject conflicting proof evidence. It cannot establish a refutation or satisfy a future verification. Unknown solver replies, timeouts and drafts produce no observation. Only validated proofs can be reused.

Compare the fresh fact against any validated prior entry, even after eviction. Recheck the latest envelope under the publication lock. Replace a matching fact, corrupt envelope or oversized file with the new result. For an apparently different fact, release the lock and validate the existing entry, including proof formulas and assignment replay. A validated contradiction triggers durable quarantine and exit 3. Otherwise allow replacement only after rechecking the bytes under the lock. Stop with an infrastructure error after four unsuccessful publication attempts. No solver or assignment replay runs under the store lock.

The first completed result cannot be withdrawn. The conflicting run records both input identities and facts in the quarantine marker. A run that fails to seal a conflict still returns an error. Retire that directory. Never clear a marker to turn a failing run into a pass.

## Scope and migration

The protocol relies on cooperating current clients, the same trusted private Unix directory, readable entries and successful publication. Existing proofs remain readable. Older clients can overwrite unfamiliar observation records. Upgrade writers together. The existing 4,096-entry and 64 MiB bounds include observations. Eviction or loss before either process sees the other result, different stores and untrusted clients remain outside the guarantee. A write failure can prevent a future comparison. Keep original reports for investigation. No change to CLI flags, report versions or dependencies.

## Validation

Run `cargo test --locked -p parallax-cli --test cold_conflict --test cache` for the two simulated publication orders, compatible writers, ineligible assignments, oversized entries and forced contradictions. Run `cargo test --locked -p parallax-engine --lib store::` for interrupted writes and quarantine, and `cargo test --locked -p parallax-engine --test cache --test graph_cache` for agreement with fresh Z3 checks.
