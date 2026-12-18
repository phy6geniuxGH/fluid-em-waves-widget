"""Benchmark entry point (`uv run fewpy-bench`). Skeleton: times the Rust test pattern."""

from __future__ import annotations

import platform
import time

import fewpy


def main() -> None:
    """Print build path, machine info and a timing for the skeleton workload."""
    n, size = 200, 256
    start = time.perf_counter()
    for t in range(n):
        fewpy.test_pattern(size, size, t)
    dt = (time.perf_counter() - start) / n
    print(f"fewpy {fewpy.APP_VERSION} core={fewpy.core_path()}")
    machine = platform.processor() or platform.machine()
    print(f"machine={machine} python={platform.python_version()}")
    print(f"test_pattern {size}x{size}: {dt * 1e3:.3f} ms/frame (measured)")


if __name__ == "__main__":
    main()
