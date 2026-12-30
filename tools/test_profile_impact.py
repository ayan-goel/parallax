"""Lightweight Linux sampler and aggregation checks. No solver required."""

import io
import os
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import profile_impact as profile


class ImpactProfile(unittest.TestCase):
    def test_tree_ignores_unrelated_tasks_and_exited_children(self):
        # Include a space and closing parenthesis in comm, a zombie with zero
        # RSS, a disappearing process and one unrelated large process.
        records = {"11": (1, 30), "12": (11, 40), "13": (12, 50),
                   "14": (11, 0), "15": (1, 500)}

        def stat(path, mode):
            self.assertEqual(mode, "rb")
            pid = Path(path).parent.name
            if pid == "16":
                raise FileNotFoundError
            parent, pages = records[pid]
            data = f"{pid} (test ) task) S {parent} " + "0 " * 19 + str(pages)
            return io.BytesIO(data.encode())

        pids = set(records) | {"1", "16"}
        with patch.object(profile, "pids", return_value=pids), patch("builtins.open", stat):
            total, live = profile.snapshot("11", {"1"})
        self.assertEqual(live, 3)
        self.assertEqual(total, 120 * profile.PAGE_KIB)

    def test_sampler_observes_resident_descendants(self):
        # Hold each generation alive until the last child exits.
        script = """
import os, time
for _ in range(2):
    pid = os.fork()
    if pid:
        os._exit(os.waitpid(pid, 0)[1] != 0)
data = bytearray(4 * 1024 * 1024)
time.sleep(.25)
"""
        sampler = profile.Sampler(5)
        pid = os.posix_spawn(sys.executable, [sys.executable, "-c", script], os.environ)
        try:
            sampler(pid)
        finally:
            _, status = os.waitpid(pid, 0)
        self.assertEqual(status, 0)
        self.assertEqual(sampler.metrics["max_resident_processes"], 3)
        self.assertGreater(sampler.metrics["sampled_peak_tree_rss_kib"], 4096)
        self.assertGreater(sampler.metrics["samples_with_descendants"], 0)

    def test_nearest_rank_p95_is_not_always_the_maximum(self):
        rows = [{"wall_ms": x, "sampled_peak_tree_rss_kib": x * 2, "solver_calls": 12}
                for x in range(20, 0, -1)]
        result = profile.summary("deep", "shared", rows)
        self.assertEqual(result["p95_ms"], 19)
        self.assertEqual(result["median_ms"], 10.5)
        self.assertEqual(result["sampled_peak_tree_rss_kib"], 40)
        self.assertEqual(result["solver_calls"], 240)

    def test_reject_incomplete_or_unobserved_runs(self):
        run = {"exit": 0, "stable": True, "samples_with_descendants": 1,
               "calls_per_side": [6, 6], "removed": [], "decisions": ["pass", "pass"]}
        for changes in ({"exit": 2}, {"stable": False}, {"samples_with_descendants": 0},
                        {"removed": ["B"]}, {"calls_per_side": [4, 8]},
                        {"decisions": ["pass", "fail"]}):
            self.assertIsNotNone(profile.validate("shared", [], {**run, **changes}))


if __name__ == "__main__":
    unittest.main()
