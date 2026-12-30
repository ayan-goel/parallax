"""Offline regression checks for the evidence relationships in the fee walkthrough."""
import copy
import unittest

from demo_fee_review import require_claims, require_identity, require_policy_audit, require_timeline


class ReviewTests(unittest.TestCase):
    def setUp(self):
        self.rows = [
            {"id": f"FEE-{i:02}", "revision": 1, "required": True, "approved": True,
             "outcome": "refuted" if i == 1 else "proven"} for i in range(1, 6)
        ]

    def test_reject_missing_repeated_or_unapproved_claims(self):
        require_claims(self.rows, failed=True)
        for field, value in (("id", "FEE-01"), ("revision", 2), ("required", False),
                             ("approved", False), ("outcome", "unknown")):
            rows = copy.deepcopy(self.rows)
            rows[1][field] = value
            with self.assertRaises(ValueError):
                require_claims(rows, failed=True)
        with self.assertRaises(ValueError):
            require_claims(self.rows[1:], failed=True)
        with self.assertRaises(ValueError):
            require_claims(self.rows, failed=False)

    def test_bind_the_commit_path_and_exact_bytes(self):
        from hashlib import sha256
        receipt = {"commit": "abc", "path": "a.rs", "sha256": sha256(b"abc").hexdigest()}
        require_identity(receipt, "abc", "a.rs", b"abc")
        for commit, path, data in [("def", "a.rs", b"abc"), ("abc", "b.rs", b"abc"),
                                   ("abc", "a.rs", b"abc\n")]:
            with self.assertRaises(ValueError):
                require_identity(receipt, commit, path, data)

    def test_policy_audit_must_preserve_the_rejected_change(self):
        review = {"saved_exit_code": 2, "queries_replayed": 3, "witnesses_checked": 1,
                  "solver_agreement": "passed", "exit_code": 0, "release_authority": False}
        require_policy_audit({"target": "git_spec_review_replay", "review": review})
        for field, value in (("saved_exit_code", 0), ("queries_replayed", 0),
                             ("witnesses_checked", 0), ("solver_agreement", "failed")):
            with self.assertRaises(ValueError):
                require_policy_audit({"target": "git_spec_review_replay", "review": dict(review, **{field: value})})

    def test_unrelated_fix_or_missing_history_fails(self):
        timeline = {
            "first_failure": {"revision": "boundary", "ids": ["FEE-01"]},
            "entries": [{"revision": "boundary", "change": "baseline"},
                        {"revision": "corrected", "change": "fix", "resolved": ["FEE-01"]}],
        }
        require_timeline(timeline)
        for key, value in (("revision", "other"), ("change", "after_gap"), ("resolved", ["FEE-02"])):
            changed = copy.deepcopy(timeline)
            changed["entries"][1][key] = value
            with self.assertRaises(ValueError):
                require_timeline(changed)


if __name__ == "__main__":
    unittest.main()
