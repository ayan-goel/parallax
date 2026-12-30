"""Cross-check complete triples independently of the timing harness."""
import unittest
from benchmark_state_cache import agree, MODES


class StateCacheTests(unittest.TestCase):
    def test_matching_decisions_are_insufficient(self):
        common = dict(case="example", repetition=1, decision="fail", exit=1, expanded="manifest",
                      engine="engine", solver="solver", outcomes={"A": "refuted", "B": "proven"})
        rows = {mode: dict(common) for mode in MODES}
        self.assertTrue(agree(rows))
        for field, value in [("outcomes", {"B": "refuted", "A": "proven"}),
                             ("expanded", "changed"), ("solver", "other"), ("repetition", 0)]:
            self.assertFalse(agree(dict(rows, cached=dict(common, **{field: value}))))
        rows.pop("forced")
        self.assertFalse(agree(rows))
