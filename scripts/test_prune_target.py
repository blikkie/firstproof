#!/usr/bin/env python3
"""Unit tests for scripts/prune_target.py."""

import os
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import prune_target


def write_sized_file(path: Path, size: int, age_days: float) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"x" * size)
    ts = time.time() - age_days * 86400.0
    os.utime(path, (ts, ts))


class PruneTargetTests(unittest.TestCase):
    def test_auto_noop_below_threshold(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / "target"
            stale = target / "debug" / "deps" / "old.rlib"
            write_sized_file(stale, 1024, age_days=10)
            rc = prune_target.main(
                ["--target-dir", str(target), "--auto", "--threshold-gb", "1.0", "--max-age-days", "3"]
            )
            self.assertEqual(rc, 0)
            self.assertTrue(stale.exists())

    def test_auto_sweeps_only_stale_above_threshold_and_respects_cross_triples(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / "target"
            stale_dep = target / "debug" / "deps" / "old_dep.rlib"
            fresh_dep = target / "debug" / "deps" / "fresh_dep.rlib"
            stale_cross_inc = target / "aarch64-apple-darwin" / "debug" / "incremental" / "old_sess" / "data"
            active_build_file = target / "debug" / "build" / "active_crate" / "out" / "gen.rs"
            write_sized_file(stale_dep, 4096, age_days=10)
            write_sized_file(fresh_dep, 4096, age_days=0.1)
            write_sized_file(stale_cross_inc, 4096, age_days=10)
            write_sized_file(active_build_file, 4096, age_days=0.1)

            # Even if the parent directory timestamp is old, a fresh inner file keeps it alive.
            old_ts = time.time() - 10 * 86400.0
            os.utime(stale_cross_inc.parent, (old_ts, old_ts))
            os.utime(active_build_file.parent.parent, (old_ts, old_ts))

            rc = prune_target.main(
                ["--target-dir", str(target), "--auto", "--threshold-gb", "0.000001", "--max-age-days", "3"]
            )
            self.assertEqual(rc, 0)
            self.assertFalse(stale_dep.exists())
            self.assertFalse(stale_cross_inc.parent.exists())
            self.assertTrue(fresh_dep.exists())
            self.assertTrue(active_build_file.exists())

    def test_prune_passes_target_dir_and_propagates_cargo_failure(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / "target"
            target.mkdir()
            with mock.patch.object(
                prune_target.subprocess,
                "run",
                return_value=subprocess.CompletedProcess(args=[], returncode=101),
            ) as mock_run:
                rc = prune_target.main(["--target-dir", str(target), "--prune"])
                self.assertEqual(rc, 101)
                mock_run.assert_called_once_with(
                    ["cargo", "clean", "--workspace", "--target-dir", str(target)],
                    check=False,
                )

    def test_dry_run_deletes_nothing(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / "target"
            stale = target / "debug" / "deps" / "old.rlib"
            write_sized_file(stale, 4096, age_days=10)
            rc = prune_target.main(
                [
                    "--target-dir",
                    str(target),
                    "--auto",
                    "--threshold-gb",
                    "0.000001",
                    "--max-age-days",
                    "3",
                    "--dry-run",
                ]
            )
            self.assertEqual(rc, 0)
            self.assertTrue(stale.exists())

    def test_safety_guard_rejects_non_target_dir_and_negative_bounds(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            wrong = Path(tmp) / "not_a_target"
            wrong.mkdir()
            self.assertEqual(prune_target.main(["--target-dir", str(wrong), "--auto"]), 2)

            target = Path(tmp) / "target"
            target.mkdir()
            self.assertEqual(
                prune_target.main(["--target-dir", str(target), "--auto", "--max-age-days", "-1"]),
                2,
            )
            self.assertEqual(
                prune_target.main(["--target-dir", str(target), "--auto", "--threshold-gb", "-0.5"]),
                2,
            )


if __name__ == "__main__":
    unittest.main()
