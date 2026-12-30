# Verify an independent review signature

A [review record](decisions/0028-approval-records.md) identifies exact manifest and model bytes. A detached signature also lets the verifier check that the record came from a key designated by a trusted local policy. Use this when review records travel separately from the protected policy.

## Try a disposable example

The [demo](../tools/demo_signed_approval.py) runs the synthetic fee example and rejects a revoked reviewer. It uses Python with `cryptography` 40 or newer to generate temporary test keys in memory and checks the exact message independently of the Rust verifier. The CLI itself needs no Python. Run from the repository root with Z3 on PATH.

```sh
cargo build --locked --release --workspace
python3 tools/demo_signed_approval.py
```

The program checks a signed result and its [replay](reviewed-replay.md), then confirms that revocation stopped both checks. It exercises interoperability. The same program controls both identities and cannot represent an independent production review.

## Protect the policy

Supply a current policy object from a trusted source outside the proposed change. It names one pair of roles. All fields are required and extra fields are rejected.

| Field | Meaning |
| --- | --- |
| `version`, `project`, `revision` | Version 1, a nonblank project name and a positive integer revision |
| `author`, `reviewer` | Distinct canonical lowercase handles matching the normalized record |
| `author_key`, `reviewer_key` | Distinct raw Ed25519 public keys, each 32 bytes encoded as 64 lowercase hexadecimal characters |
| `not_before`, `expires_at` | Unsigned Unix seconds. The first instant is included and the last is excluded. |
| `revoked` | Set to true to deny the policy even within the validity window |

Establish role ownership independently. The author key helps detect reused identity material. The signature verifies the reviewer's key. It does not authenticate the author or determine who controls two different accounts. Use a trusted clock and an external policy distribution mechanism that prevents rollback. A candidate-controlled policy, invocation or verifier can defeat this check.

## Review and sign

1. Independently review every requirement, guard, definition, observed output, assumption and file identity. Review the rationale and ensure the record matches the precise approved file bytes. Keep the signer separate from the author.
2. Run `parallax approval-message` with the four input flags shown below. It validates the files and policy before emitting only the signing bytes. Input limits are 1 MiB per file.
3. Have the authorized reviewer check the message against the reviewed files and current policy, then sign it with standard Ed25519 in their own signing service. Store the raw 64-byte signature separately. Parallax never needs a private key.

```text
parallax approval-message --spec SPEC --model MODEL --approval-record RECORD --approval-policy POLICY
parallax verify --spec SPEC --model MODEL --approval-record RECORD --approval-policy POLICY --approval-signature SIGNATURE --format json
```

The message has three ASCII lines, each ending in a single LF including the last. The first is `parallax-approval-v1`. The second is the lowercase hexadecimal SHA-256 of the exact policy bytes. The third is the same digest of the record bytes. Formatting changes invalidate these identities. Reuse on identical files under the same current policy is intentional. Change the protected policy revision to invalidate existing signatures, including after key rotation.

## Enforce the check

Pin all signed review flags in a protected job. Omitting both signature options selects the original trusted-record workflow. A partial set is invalid. A valid signature never approves a draft, bypasses a baseline check or converts a failed proof into a pass.

Read `signed_model` v1 JSON. The authorization includes the project, policy revision, policy and signature digests, check time and expiry. The approval receipt identifies the exact record, roles, requirement revisions and reviewed files. Only the verification step can establish the claims. Invalid signatures or policies exit 2 before solver lookup. File failures exit 3. After admission the usual verification decision and exit codes apply. See [decision 0052](decisions/0052-signed-approval.md).
