"""Capture PNG screenshots of every built-in preset into `docs/media/`.

Drives `fluid_em_waves_widget --preset <id> --frames <N> --screenshot <path>`. Under
`--frames` the app advances exactly one simulation step per frame, so N is a step count
independent of machine speed. Each preset is captured in two variants: the compact
window in the dark theme (`<id>.png`) and the expanded window in the light theme
(`<id>_light.png`). Stdlib only.
"""

from __future__ import annotations

import argparse
import os
import struct
import subprocess
import sys
import zlib
from dataclasses import dataclass
from pathlib import Path

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"


@dataclass(frozen=True)
class PresetCapture:
    """Capture specification for one preset (step counts chosen by eye on Medium tier)."""

    preset_id: str
    mode: str
    default_frames: int


@dataclass(frozen=True)
class Variant:
    """Window and theme combination; `suffix` is appended to the preset id in the file name."""

    name: str
    suffix: str
    args: tuple[str, ...]


PRESETS: tuple[PresetCapture, ...] = (
    # Fluid (Mode A)
    PresetCapture("von_karman", "fluid", 2600),
    PresetCapture("jet", "fluid", 1700),
    PresetCapture("two_vortices", "fluid", 600),
    PresetCapture("lid_cavity", "fluid", 3600),
    # Electromagnetic (Mode B)
    PresetCapture("double_slit", "em", 830),
    PresetCapture("convex_lens", "em", 600),
    PresetCapture("waveguide_bend", "em", 860),
    PresetCapture("corner_reflector", "em", 440),
    PresetCapture("phased_array", "em", 660),
)

VARIANTS: tuple[Variant, ...] = (
    Variant("dark", "", ("--theme", "dark")),
    Variant("light", "_light", ("--theme", "light", "--expanded")),
)


def default_exe_path(repo_root: Path) -> Path:
    """Return the default release binary path for the current platform."""
    suffix = ".exe" if sys.platform == "win32" else ""
    return repo_root / "target" / "release" / f"fluid_em_waves_widget{suffix}"


def build_command(
    exe: Path,
    spec: PresetCapture,
    out_path: Path,
    frames_override: int | None = None,
    variant: Variant = VARIANTS[0],
) -> list[str]:
    """Build the CLI invocation for capturing a single preset screenshot."""
    frames = frames_override if frames_override is not None else spec.default_frames
    return [
        str(exe),
        "--preset",
        spec.preset_id,
        "--frames",
        str(frames),
        *variant.args,
        "--screenshot",
        str(out_path),
    ]


def select_presets(names: list[str] | None) -> list[PresetCapture]:
    """Filter canonical presets by requested IDs, deduplicating and preserving canonical order."""
    if not names:
        return list(PRESETS)
    valid_ids = {p.preset_id for p in PRESETS}
    missing = [n for n in names if n not in valid_ids]
    if missing:
        valid = ", ".join(p.preset_id for p in PRESETS)
        raise ValueError(f"unknown preset(s): {', '.join(missing)} (valid: {valid})")
    requested = set(names)
    return [p for p in PRESETS if p.preset_id in requested]


def select_variants(name: str) -> list[Variant]:
    """Return the variants for `name` ('all' gives every variant in canonical order)."""
    return [v for v in VARIANTS if name in ("all", v.name)]


def read_png_rgba(path: Path) -> tuple[int, int, bytes]:
    """Decode an 8-bit RGBA, non-interlaced PNG with filter-0 rows (what the app writes)."""
    data = path.read_bytes()
    if not data.startswith(PNG_SIGNATURE):
        raise ValueError("missing PNG signature")
    pos, idat, ihdr = len(PNG_SIGNATURE), bytearray(), b""
    while pos + 8 <= len(data):
        length = struct.unpack(">I", data[pos : pos + 4])[0]
        kind, body = data[pos + 4 : pos + 8], data[pos + 8 : pos + 8 + length]
        if kind == b"IHDR":
            ihdr = body
        elif kind == b"IDAT":
            idat += body
        pos += 12 + length
    if len(ihdr) != 13 or ihdr[8:13] != bytes([8, 6, 0, 0, 0]):
        raise ValueError("expected 8-bit RGBA non-interlaced PNG")
    w, h = struct.unpack(">II", ihdr[:8])
    raw, stride = zlib.decompress(bytes(idat)), w * 4 + 1
    if len(raw) != stride * h or any(raw[r * stride] != 0 for r in range(h)):
        raise ValueError("unexpected PNG row layout or filter")
    return w, h, b"".join(raw[r * stride + 1 : (r + 1) * stride] for r in range(h))


def _is_valid_png(path: Path) -> bool:
    """True if `path` decodes as the app's PNG format and is not a single flat colour."""
    if not path.is_file():
        return False
    try:
        _, _, rgba = read_png_rgba(path)
    except (ValueError, zlib.error, struct.error):
        return False
    return len(rgba) >= 8 and rgba != rgba[:4] * (len(rgba) // 4)


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    repo_root = Path(__file__).resolve().parent.parent
    parser = argparse.ArgumentParser(description="Capture preset screenshots into docs/media/.")
    parser.add_argument(
        "--exe",
        type=Path,
        default=default_exe_path(repo_root),
        help="Path to fluid_em_waves_widget release executable.",
    )
    parser.add_argument(
        "--out-dir",
        type=Path,
        default=repo_root / "docs" / "media",
        help="Destination directory for PNG files.",
    )
    parser.add_argument(
        "--preset",
        action="append",
        dest="presets",
        help="Preset ID to capture (repeatable; defaults to all 9 presets).",
    )
    parser.add_argument(
        "--frames",
        type=int,
        default=None,
        help="Override the step count for all selected presets.",
    )
    parser.add_argument(
        "--variant",
        choices=["all", *(v.name for v in VARIANTS)],
        default="all",
        help="dark: compact window, dark theme; light: expanded window, light theme.",
    )
    parser.add_argument(
        "--smoke",
        action="store_true",
        help="Also capture step 1 (`<name>_step1.png`) and fail if the final image equals it.",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Print commands without launching the executable.",
    )
    return parser.parse_args(argv)


def _capture(cmd_for, dest: Path, out_dir: Path, label: str) -> bool:
    """Run one capture into a temp file and move it to `dest` only if it is a valid PNG."""
    tmp = out_dir / f".{dest.stem}.{os.getpid()}.tmp.png"
    tmp.unlink(missing_ok=True)
    try:
        subprocess.run(cmd_for(tmp), check=True)
        if not _is_valid_png(tmp):
            tmp.unlink(missing_ok=True)
            print(f"error: capture for '{label}' did not write a valid PNG: {tmp}", file=sys.stderr)
            return False
        tmp.replace(dest)
        return True
    except Exception:
        tmp.unlink(missing_ok=True)
        raise


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    if args.frames is not None and args.frames <= 0:
        print("error: --frames must be positive", file=sys.stderr)
        return 2
    try:
        selected = select_presets(args.presets)
    except ValueError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2
    variants = select_variants(args.variant)

    if not args.dry_run:
        if not args.exe.is_file():
            print(f"error: executable not found: {args.exe}", file=sys.stderr)
            return 1
        args.out_dir.mkdir(parents=True, exist_ok=True)

    for spec in selected:
        for variant in variants:
            dest = args.out_dir / f"{spec.preset_id}{variant.suffix}.png"

            label = f"{spec.preset_id}/{variant.name}"
            runs = [(dest, args.frames)]
            if args.smoke:
                runs.insert(0, (dest.with_name(f"{dest.stem}_step1.png"), 1))
            for path, frames in runs:

                def cmd_for(p: Path, spec=spec, variant=variant, frames=frames) -> list[str]:
                    return build_command(args.exe, spec, p, frames, variant)

                if args.dry_run:
                    print(" ".join(cmd_for(path)))
                elif not _capture(cmd_for, path, args.out_dir, label):
                    return 1
            if args.smoke and not args.dry_run:
                if read_png_rgba(runs[0][0]) == read_png_rgba(dest):
                    print(f"error: '{label}' did not change after step 1", file=sys.stderr)
                    return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
