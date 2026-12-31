#!/usr/bin/env python3
"""Age-based garbage collector for Cargo's `target/` directory.

Keeps recent build artifacts warm while removing stale hashed files in `deps/`,
`incremental/`, and `build/` so repeated feature/flag/toolchain cycles do not
accumulate unbounded gigabytes on disk.

Note: On Linux `noatime` mounts and default macOS APFS, reading `.rlib`/`.rmeta`
files does not reliably advance `st_atime`, so `--max-age-days` behaves mainly
as age since last write; bump `--max-age-days` if stable deps are swept often.
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path
from typing import Iterable


def format_bytes(num_bytes: int) -> str:
    units = ("B", "KiB", "MiB", "GiB", "TiB")
    value = float(num_bytes)
    for unit in units:
        if value < 1024.0 or unit == units[-1]:
            return f"{value:.2f} {unit}" if unit != "B" else f"{int(value)} B"
        value /= 1024.0
    return f"{num_bytes} B"


def entry_size_and_last_touched(path: Path) -> tuple[int, float]:
    """Return `(apparent_bytes, latest_timestamp)` without relying on dir `atime`.

    Opening directories via `os.walk` can update directory `st_atime` on `relatime`
    mounts, so directory staleness is computed from contained files' `max(mtime, atime)`,
    falling back to the directory's own `mtime` only when it contains no files.
    """
    if path.is_symlink():
        return 0, time.time()
    if path.is_file():
        try:
            st = path.stat(follow_symlinks=False)
            return st.st_size, max(st.st_mtime, st.st_atime)
        except OSError:
            return 0, time.time()

    total = 0
    latest_ts = 0.0
    saw_file = False
    for root, _dirs, files in os.walk(path, followlinks=False):
        for name in files:
            fp = os.path.join(root, name)
            try:
                if os.path.islink(fp):
                    continue
                st = os.stat(fp, follow_symlinks=False)
                total += st.st_size
                ts = max(st.st_mtime, st.st_atime)
                if ts > latest_ts:
                    latest_ts = ts
                saw_file = True
            except OSError:
                continue
    if not saw_file:
        try:
            latest_ts = path.stat(follow_symlinks=False).st_mtime
        except OSError:
            latest_ts = time.time()
    return total, latest_ts


def dir_size_bytes(path: Path) -> int:
    if not path.exists():
        return 0
    total = 0
    for root, _dirs, files in os.walk(path, followlinks=False):
        for name in files:
            fp = os.path.join(root, name)
            try:
                if not os.path.islink(fp):
                    total += os.stat(fp, follow_symlinks=False).st_size
            except OSError:
                continue
    return total


def collect_target_subdirs(target_dir: Path, names: Iterable[str]) -> list[Path]:
    found: list[Path] = []
    name_set = set(names)
    for depth_pattern in ("*/*", "*/*/*"):
        for candidate in sorted(target_dir.glob(depth_pattern)):
            if candidate.name in name_set and candidate.is_dir() and not candidate.is_symlink():
                found.append(candidate)
    return found


def remove_path(path: Path, dry_run: bool) -> bool:
    if dry_run:
        return True
    try:
        if path.is_dir() and not path.is_symlink():
            shutil.rmtree(path)
        else:
            path.unlink(missing_ok=True)
        return True
    except OSError:
        return False


def sweep_stale(
    target_dir: Path,
    subdirs: Iterable[str],
    max_age_days: float,
    dry_run: bool,
) -> tuple[int, int]:
    cutoff = time.time() - max_age_days * 86400.0
    freed = 0
    removed = 0
    for bucket in collect_target_subdirs(target_dir, subdirs):
        try:
            children = list(bucket.iterdir())
        except OSError:
            continue
        for child in children:
            if child.is_symlink():
                continue
            size, latest_ts = entry_size_and_last_touched(child)
            if latest_ts < cutoff and remove_path(child, dry_run):
                freed += size
                removed += 1
    return removed, freed


def validate_target_dir(target_dir: Path, allow_any_dir: bool) -> None:
    resolved = target_dir.resolve()
    if resolved == resolved.parent:
        raise ValueError(f"Refusing to prune root directory: {resolved}")
    if not allow_any_dir and resolved.name != "target":
        raise ValueError(
            f"Refusing to prune directory not named 'target': {resolved} "
            "(pass --allow-any-dir to override)"
        )


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Prune stale Cargo build artifacts.")
    parser.add_argument(
        "--target-dir",
        type=Path,
        default=Path("target"),
        help="Path to Cargo target directory (default: target).",
    )
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument(
        "--auto",
        action="store_true",
        help="Sweep stale artifacts only if target/ exceeds --threshold-gb.",
    )
    mode.add_argument(
        "--prune",
        action="store_true",
        help="Run cargo clean --workspace, delete incremental caches, and sweep stale deps.",
    )
    parser.add_argument(
        "--max-age-days",
        type=float,
        default=None,
        help="Delete artifacts older than this many days (default: 3 for --auto, 7 for --prune).",
    )
    parser.add_argument(
        "--threshold-gb",
        type=float,
        default=8.0,
        help="Size threshold in GiB that triggers --auto sweep (default: 8.0).",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Report what would be removed without deleting files.",
    )
    parser.add_argument(
        "--allow-any-dir",
        action="store_true",
        help="Allow --target-dir names other than 'target' (intended for tests).",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    target_dir: Path = args.target_dir
    try:
        validate_target_dir(target_dir, args.allow_any_dir)
    except ValueError as exc:
        print(f"Error: {exc}", file=sys.stderr)
        return 2

    if args.max_age_days is not None and args.max_age_days < 0.0:
        print("Error: --max-age-days must be non-negative.", file=sys.stderr)
        return 2
    if args.threshold_gb < 0.0:
        print("Error: --threshold-gb must be non-negative.", file=sys.stderr)
        return 2

    if not target_dir.exists():
        if args.prune:
            print(f"{target_dir}/ does not exist; nothing to prune.")
        return 0

    max_age_days = args.max_age_days
    if max_age_days is None:
        max_age_days = 3.0 if args.auto else 7.0

    before = dir_size_bytes(target_dir)

    if args.auto:
        threshold_bytes = int(args.threshold_gb * (1024**3))
        if before <= threshold_bytes:
            return 0
        removed, freed = sweep_stale(
            target_dir,
            ("deps", "incremental", "build"),
            max_age_days=max_age_days,
            dry_run=args.dry_run,
        )
        after = max(0, before - freed) if args.dry_run else dir_size_bytes(target_dir)
        verb = "Would sweep" if args.dry_run else "Swept"
        print(
            f"ℹ️  {verb} {format_bytes(freed)} ({removed} stale entries > {max_age_days:g}d) "
            f"from {target_dir}/ ({format_bytes(before)} -> {format_bytes(after)})."
        )
        if after > threshold_bytes:
            print(
                f"ℹ️  {target_dir}/ is still {format_bytes(after)} (>{args.threshold_gb:g} GiB). "
                "Run 'make prune' to clear workspace outputs and incremental caches."
            )
        return 0

    # --prune mode
    print(f"{target_dir}/ before: {format_bytes(before)}")
    if not args.dry_run:
        res = subprocess.run(
            ["cargo", "clean", "--workspace", "--target-dir", str(target_dir)],
            check=False,
        )
        if res.returncode != 0:
            print(
                f"Error: cargo clean failed with exit code {res.returncode}.",
                file=sys.stderr,
            )
            return res.returncode

    inc_removed = 0
    inc_freed = 0
    for inc_dir in collect_target_subdirs(target_dir, ("incremental",)):
        size, _ = entry_size_and_last_touched(inc_dir)
        if remove_path(inc_dir, args.dry_run):
            inc_freed += size
            inc_removed += 1
    dep_removed, dep_freed = sweep_stale(
        target_dir,
        ("deps",),
        max_age_days=max_age_days,
        dry_run=args.dry_run,
    )
    after = max(0, before - inc_freed - dep_freed) if args.dry_run else dir_size_bytes(target_dir)
    verb = "Would prune" if args.dry_run else "Pruned"
    print(
        f"{target_dir}/ after:  {format_bytes(after)} "
        f"({verb} {inc_removed} incremental dirs, {dep_removed} stale deps > {max_age_days:g}d)."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
