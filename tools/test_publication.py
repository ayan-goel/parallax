"""Check the benchmark's independent eviction and provenance checks."""

import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import bench_publication as bench


def report(spec, duration):
    return {"spec_sha256": spec, "model_sha256": "model", "results": [{
        "cache": {"key": "shared", "smt_prefix": "prefix",
                  "origin_spec_sha256": spec, "origin_model_sha256": "model"},
        "queries": [{"elapsed_ms": duration}],
    }]}


class PublicationTests(unittest.TestCase):
    def test_origins_follow_final_publisher_per_key(self):
        writes = [report("first", 1), report("second", 2)]
        reads = [report("first", 1), report("first", 1)]
        self.assertEqual(bench.check_origins(writes, reads, False), {"shared": "cold"})
        with self.assertRaisesRegex(RuntimeError, "stale origin"):
            bench.check_origins(writes, reads, True)
        for wrong in [report("other", 1), report("second", 1), report("second", 2)]:
            with self.subTest(wrong=wrong), self.assertRaises(RuntimeError):
                bench.check_origins(writes, [reads[0], wrong], False)

    def test_same_bytes_and_count_cannot_hide_wrong_victim(self):
        with tempfile.TemporaryDirectory() as d, patch.object(bench, "ENTRY_LIMIT", 2):
            root = Path(d)
            (root / "proof").write_bytes(b"proof")
            (root / "first").write_bytes(b"x")
            aged = {"first": 1, "second": 1}
            with self.assertRaisesRegex(RuntimeError, "eviction"):
                bench.inventory(root, aged, {"proof"})
            (root / "first").rename(root / "second")
            self.assertEqual(bench.inventory(root, aged, {"proof"})["evicted"], 1)


if __name__ == "__main__":
    unittest.main()
