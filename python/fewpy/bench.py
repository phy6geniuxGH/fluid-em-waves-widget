"""Run the release desktop frame benchmark from a source checkout."""

from __future__ import annotations

import platform
import subprocess
from pathlib import Path


def cpu_name() -> str:
    """Prefer the processor model over the instruction set name."""
    system = platform.system()
    try:
        if system == "Windows":
            import winreg

            key = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"
            with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, key) as cpu:
                return winreg.QueryValueEx(cpu, "ProcessorNameString")[0].strip()
        if system == "Darwin":
            return subprocess.check_output(
                ["sysctl", "-n", "machdep.cpu.brand_string"], text=True
            ).strip()
        for line in Path("/proc/cpuinfo").read_text().splitlines():
            name, _, value = line.partition(":")
            if name.strip() == "model name":
                return value.strip()
    except (OSError, subprocess.CalledProcessError):
        pass
    return platform.processor() or platform.machine()


def main() -> None:
    root = Path(__file__).resolve().parents[2]
    if not (root / "bench/frames.rs").is_file():
        raise SystemExit("Run uv run fewpy-bench from the source checkout.")
    print(f"Measured CPU (central processing unit) | {cpu_name()} | release profile", flush=True)
    subprocess.run(
        ["cargo", "run", "--locked", "--release", "-p", "few_app", "--example", "frames"],
        cwd=root,
        check=True,
    )


if __name__ == "__main__":
    main()
