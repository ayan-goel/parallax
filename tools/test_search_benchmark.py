"""Keep the original six workload denominators separate from the prefix experiment."""
import tempfile
from pathlib import Path
import unittest

from benchmark_state_search import workload


class StateCases(unittest.TestCase):
    def test_only_explicit_extension_adds_crash_windows(self):
        with tempfile.TemporaryDirectory() as directory:
            original = list(workload(Path(directory)))
            expanded = list(workload(Path(directory), include_provider_gap=True))
        self.assertEqual(len(original), 6)
        self.assertEqual(expanded[:6], original)
        self.assertEqual([(key, status, count) for key, _, status, count in expanded[6:]],
                         [("final_lookup", "exhausted", 1365),
                          ("always_retry", "found", 115), ("always_skip", "found", 35)])


if __name__ == "__main__":
    unittest.main()
