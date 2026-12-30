"""Exercise the detached approval check with disposable synthetic identities."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from time import time

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey


def main():
    binary = Path("target/release/parallax").resolve()
    spec = Path("examples/fees/spec.json")
    model = Path("examples/fees/correct.json")
    # Test only. A deployment must establish the author and reviewer independently.
    author = Ed25519PrivateKey.generate()
    reviewer = Ed25519PrivateKey.generate()
    now = int(time())
    policy = {
        "version": 1, "project": "synthetic-fees-demo", "revision": 1,
        "reviewer": "demo-reviewer", "author": "demo-author",
        "author_key": author.public_key().public_bytes_raw().hex(),
        "reviewer_key": reviewer.public_key().public_bytes_raw().hex(),
        "not_before": now - 1, "expires_at": now + 600, "revoked": False,
    }
    record = {
        "version": 1, "reviewer": "demo-reviewer", "author": "demo-author",
        "rationale": "Synthetic signature interoperability test only.",
        "spec_sha256": sha256(spec.read_bytes()).hexdigest(),
        "source_sha256": sha256(model.read_bytes()).hexdigest(),
    }

    with TemporaryDirectory() as directory:
        root = Path(directory)
        record_path = root / "review.json"
        record_path.write_bytes(json.dumps(record).encode())
        policy_path = root / "policy.json"
        policy_path.write_bytes(json.dumps(policy).encode())
        signature = root / "review.sig"
        args = ["--spec", spec, "--model", model, "--approval-record", record_path,
                "--approval-policy", policy_path]
        message = subprocess.check_output([binary, "approval-message", *args])
        expected = ("parallax-approval-v1\n"
                    f"{sha256(policy_path.read_bytes()).hexdigest()}\n"
                    f"{sha256(record_path.read_bytes()).hexdigest()}\n").encode()
        if message != expected:
            raise RuntimeError("unexpected signing message")
        signature.write_bytes(reviewer.sign(expected))
        command = [binary, "verify", *args, "--approval-signature", signature,
                   "--format", "json"]
        result = json.loads(subprocess.check_output(command))
        if result["target"] != "signed_model" or result["verification"]["decision"] != "pass":
            raise RuntimeError("expected a valid signature and five proven claims")
        policy["revoked"] = True
        policy_path.write_bytes(json.dumps(policy).encode())
        rejected = subprocess.run(command, stdout=subprocess.PIPE, check=False)
        if rejected.returncode != 2 or json.loads(rejected.stdout)["verification"] is not None:
            raise RuntimeError("revocation did not block the solver")
        print("Signed synthetic model passed. Revocation stopped verification.")


if __name__ == "__main__":
    main()
