"""The paired graph experiment must detect stale copies and missing sites."""
import unittest

from graph_benchmark import check_origins, expected_origins


class SharedEvidence(unittest.TestCase):
    def setUp(self):
        proof = {"decision": "pass", "results": [{"id": "CAP", "outcome": "proven"}]}
        self.report = {
            "version": 2, "callee_origins": {"capped": "stage0"},
            "calls": [{"name": name, "callee": proof} for name in ("stage0", "capped")],
        }

    def test_no_repeated_calls_on_control(self):
        self.assertEqual(expected_origins(4), {})
        self.assertEqual(expected_origins(8), {
            "stage1": "stage0", "stage2": "stage0", "stage3": "stage0", "capped": "stage0",
        })

    def test_cannot_suppress_query_counts_with_wrong_origin(self):
        self.assertEqual(check_origins(self.report, 5), [])
        self.report["callee_origins"] = {"capped": "capped"}
        self.assertTrue(check_origins(self.report, 5))

    def test_mismatched_proof_or_missing_site(self):
        self.report["calls"][1]["callee"] = {"decision": "fail"}
        self.assertTrue(check_origins(self.report, 5))
        self.report["calls"].pop()
        self.assertTrue(check_origins(self.report, 5))


if __name__ == "__main__":
    unittest.main()
