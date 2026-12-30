"""Metadata checks only. Run replay.py and compare separately for native evidence."""
from collections import Counter
import json
import unittest

from replay import CASES, CONTROLS, HASHES, ROOT, verify


class TrialTests(unittest.TestCase):
    def test_fixed_denominators(self):
        reserve = json.loads((ROOT / "reserve.json").read_text())
        self.assertEqual((len(CASES), len(reserve)), (10, 20))
        self.assertEqual(len({(x["repo"], x["pr"]) for x in CASES + reserve}), 30)
        self.assertEqual(len({r["repo"] for r in CASES}), 4)
        self.assertEqual({r["repo"] for r in reserve} - {r["repo"] for r in CASES},
                         {"date-fns/date-fns"})
        self.assertEqual(Counter(r["kind"] for r in CASES),
                         {"refactor": 3, "change": 3, "fix": 4})
        self.assertEqual(Counter(r["provisional"] for r in reserve),
                         {"refactor": 5, "change": 15})
        for row in CASES + reserve:
            self.assertNotEqual(row["base"], row["head"])
            for key in ("base", "head"):
                self.assertRegex(row[key], r"^[0-9a-f]{40}$")

    def test_pins_and_controls(self):
        self.assertEqual(len(HASHES), 20)
        self.assertEqual(set(CONTROLS), {str(r["pr"]) for r in CASES if "gap" not in r})
        for case in CASES:
            for key in ("base", "head"):
                hashes = HASHES[case[key]]
                self.assertEqual(set(hashes), {case["path"], *case.get("dependencies", [])})
                for digest in hashes.values():
                    self.assertRegex(digest, r"^[0-9a-f]{64}$")
        with self.assertRaises(ValueError):
            verify(b"wrong source", HASHES[CASES[0]["base"]][CASES[0]["path"]])

    def test_paired_examples(self):
        report = json.loads((ROOT / "observations.json").read_text())
        self.assertEqual(report["version"], 1)
        # No missing measurement may be counted as a match.
        differences = {}
        for case, row in zip(CASES, report["observations"], strict=True):
            for key in ("repo", "pr"):
                self.assertEqual(row[key], case[key])
            if "gap" in case:
                self.assertEqual(row["gap"], case["gap"])
                self.assertFalse({"base", "head"} & set(row))
                continue
            examples = zip(case["inputs"], row["base"], row["head"], strict=True)
            differences[row["pr"]] = [args for args, a, b in examples if a != b]
        self.assertEqual(sum(len(r["inputs"]) for r in CASES), 33)
        self.assertEqual(differences, {
            711: [[0, 10], [10, 10], [20, 10]],
            3244: [CASES[1]["inputs"][1]],
            79: [[1.2345, 3.1]],
            218: [[[1, 2, 3], -1]],
            167: [], 288: [], 564: [],
        })


if __name__ == "__main__":
    unittest.main()
