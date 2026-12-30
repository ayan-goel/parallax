"""Preserve the original inventory and reject partial reachability evidence."""
import copy
import json
from pathlib import Path
import tempfile
import unittest

import benchmark_finance as finance
from finance_trace import validate


class FinanceV2(unittest.TestCase):
    def test_new_corpus_preserves_v1_models_and_splits(self):
        legacy = json.loads(finance.CORPUS.read_bytes())
        self.assertEqual(legacy, finance.load_corpus(1)[0])
        extended, _ = finance.load_corpus(2)
        self.assertEqual(extended["version"], 2)
        for family, old in legacy["families"].items():
            suite = extended["families"][family]
            self.assertEqual(old["split"], suite["split"])
            for name, digest in old["sha256"].items():
                self.assertEqual(digest, suite["sha256"][name])
            self.assertEqual(old["cases"], [{k: v for k, v in case.items() if k != "trace"}
                                            for case in suite["cases"]])

    def test_all_case_claim_denominators_and_history_inputs(self):
        corpus, _ = finance.load_corpus(2)
        with tempfile.TemporaryDirectory() as root:
            cases = []
            for family, suite in corpus["families"].items():
                cases.extend(finance.freeze(family, suite, Path(root) / family))
            self.assertEqual(len(cases), 27)
            self.assertEqual(len({c["label"] for c in cases}), 27)
            self.assertEqual(sum(len(c["ids"]) for c in cases), 318)
            self.assertEqual(sum(bool(c["refuted"]) for c in cases), 18)
            self.assertEqual(sum("trace" in c for c in cases), 25)
            for case in cases:
                if "trace" in case:
                    label = case["trace"]
                    self.assertEqual(bool(label["first"]), bool(case["refuted"]))
                    self.assertIn(label["history"], case["inputs"])
                    self.assertTrue(set(label["violated"]) <= set(case["refuted"]))

    def test_reject_unrelated_reduced_transition_and_incomplete_history(self):
        step = {"index": 2, "post_invariant": True, "evaluation": {"outputs": {"credit": "40"}},
                "unresolved": [], "violated": ["DUP"]}
        original = {"initial_invariant": True, "stopped_reason": None, "unresolved_required": 0,
                    "events_requested": 2, "steps": [dict(step, index=1, violated=[]), step]}
        history = {"constants": {}, "events": [{"action": "0"}, {"action": "1"}]}
        doc = {"target": "trace_reduction", "version": 1, "exit_code": 0,
               "release_authority": False, "status": "reproduced", "failure_event": 2,
               "kept_events": [2], "original": original,
               "reduced": dict(original, events_requested=1, steps=[dict(step, index=1)]),
               "history": dict(history, events=history["events"][1:])}
        label = {"first": 2, "violated": ["DUP"], "invariant": True}
        validate(doc, history, label)
        for path, value in [(("kept_events",), [1]), (("history", "events"), []),
                            (("reduced", "steps", 0, "violated"), []),
                            (("original", "steps", 0, "post_invariant"), False),
                            (("original", "stopped_reason"), "stopped"),
                            (("original", "unresolved_required"), 1)]:
            edit = copy.deepcopy(doc)
            cell = edit
            for part in path[:-1]:
                cell = cell[part]
            cell[path[-1]] = value
            with self.assertRaises(ValueError):
                validate(edit, history, label)


if __name__ == "__main__":
    unittest.main()
