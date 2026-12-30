"""Check that the refund walkthrough rejects misleading evidence."""
from copy import deepcopy
import unittest

from demo_state_review import check_claims, check_history, check_journal, check_payments, IDS


def step(amount):
    return {"evaluation": {"outputs": {"credit": amount}}}


class StateReviewTests(unittest.TestCase):
    def test_approval_and_each_outcome_are_mandatory(self):
        rows = [dict(id=name, revision=1, approved=True, required=True, outcome="proven") for name in IDS]
        check_claims(rows, False)
        for field, value in [("id", "IND-STEP"), ("revision", 2), ("approved", False),
                             ("required", False), ("outcome", "unknown")]:
            edited = deepcopy(rows)
            edited[0][field] = value
            with self.assertRaises(ValueError):
                check_claims(edited, False)
        with self.assertRaises(ValueError):
            check_claims(rows[:-1], False)
        with self.assertRaises(ValueError):
            check_claims(rows, True)

    def test_total_and_when_the_money_moved_must_both_match(self):
        result = {"status": "original_only_failed", "original_failure": 5,
                  "replacement_failure": None, "first_difference": 5,
                  "original": {"steps": [step(x) for x in ("0","0","40","0","0","40","0")]},
                  "replacement": {"steps": [step(x) for x in ("0","0","40","0","0","0","0")]},
                  "first_output_changes": {
                      "credit": {"event": 6, "before": "40", "after": "0"},
                      "next_receipt": {"event": 5, "before": "false", "after": "true"}}}
        check_payments(result, "backlog")
        for old, new in [(2, 0), (5, 6)]:
            altered = deepcopy(result)
            steps = altered["original"]["steps"]
            steps[old], steps[new] = steps[new], steps[old]
            with self.assertRaises(ValueError):
                check_payments(altered, "backlog")
        result["replacement"]["steps"][-1] = step("40")
        with self.assertRaises(ValueError):
            check_payments(result, "backlog")

    def test_even_a_redundant_journal_read_breaks_the_event_contract(self):
        check_journal({"bindings": [{"name": "next_issued", "value": {"ref": "issued"}}]})
        for name in ["issued", "next_issued"]:
            hidden = {"if": [{"bool": False}, {"ref": name}, {"bool": False}]}
            with self.assertRaises(ValueError):
                check_journal({"bindings": [{"name": "clear", "value": hidden}]})

    def test_a_fix_requires_the_same_policy_with_no_gap(self):
        ids = ["IND-STEP", "RET-05"]
        report = {"first_failure": {"revision": "early", "ids": ids},
                  "entries": [{"revision": "original", "change": "baseline"},
                              {"revision": "early", "change": "regression", "new_failures": ids},
                              {"revision": "corrected", "change": "fix", "resolved": ids}]}
        check_history(report)
        for key, bad in [("change", "after_gap"), ("resolved", ["RET-05"]), ("revision", "other")]:
            altered = deepcopy(report)
            altered["entries"][2][key] = bad
            with self.assertRaises(ValueError):
                check_history(altered)
