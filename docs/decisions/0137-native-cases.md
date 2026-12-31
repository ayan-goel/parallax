# 0137 · Replay reviewed dependencies in a local offline worker

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

Some real packages require features such as Intl that the portable WebAssembly guest lacks. Replacing the dependency with a guessed implementation would give a misleading price. Keep a separate operator-only CLI for replay on a preinstalled Node image, with an optional reviewed package pack. The hosted server cannot launch this worker. Its results never fill the automatic web score.

## Isolation and assumptions

Read committed blobs without checking out a proposed revision. An external manifest names the reviewed lock file and its SHA-256, package versions, SHA-512 tarball pins and selected JavaScript entry points. The operator is responsible for matching the version, entry and transitive closure to the lock. This is not a general lockfile resolver. At most ten reviewed packages, two MB compressed per archive and eight MB combined. Reject differing lock bytes, integrity mismatches and install scripts. Preparation may read the public npm registry on explicit invocation. Replays only read the local cache. Do not install package scripts or native extensions. Only simple root entries and explicitly reviewed ES import roots qualify. Hosted dependency restrictions stay unchanged.

The operator supplies a local Docker image by immutable ID. Pass the prepared batch by stdin with no host mounts. Use a read-only filesystem, no network, no Linux capabilities, no new privileges, an empty environment except PATH, unprivileged UID, limited memory, one CPU, a process cap and an outer deadline. Check each synchronous expression in independent JavaScript realms with dynamic code generation disabled and an inner timeout. Node's VM is not a security boundary. Container isolation and operator review are essential. Do not attach Docker to a hosted API or use this local experiment for mutually untrusted tenants.

Observe finite scalar results only. Require the untouched call, traced call and repeat to agree and the actual target to be reached. Omit unsupported results, name remaining operations and record the revision, probe and manifest identities. Exit 2 indicates missing evidence. Evidence is diagnostic only, including on exit 0. No automated release or proof claim.

## Validation

Run the sandbox and setup tests, then [the native comparison](../../benchmarks/rulebook/state/README.md). Compare the same assertion sites in a different runtime. Separately execute the actual upstream unit suite for a reviewed case. Neither a passing suite nor engine agreement establishes complete behavior. No hosted deployment or migration.
