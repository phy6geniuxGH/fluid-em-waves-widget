"""Capture deterministic frame strides and encode the README demo GIFs with FFmpeg.

Requires the optimized app at ``target/release`` and the FFmpeg command on ``PATH``.
Temporary frames live under the repository's ignored ``target`` directory.
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

FPS = 20
MAX_GIF_BYTES = 2 * 1024 * 1024
ROOT = Path(__file__).resolve().parent.parent


@dataclass(frozen=True)
class DemoClip:
    preset: str
    start: int
    end: int
    stride: int
    filename: str
    palette_colors: int
    palette_filter: str

    @property
    def steps(self) -> range:
        return range(self.start, self.end + 1, self.stride)


CLIPS = (
    DemoClip(
        "von_karman",
        350,
        666,
        4,
        "fluid_demo.gif",
        256,
        "paletteuse=dither=bayer",
    ),
    DemoClip(
        "double_slit",
        550,
        866,
        5,
        "em_demo.gif",
        24,
        "paletteuse=dither=none",
    ),
)


def default_exe_path() -> Path:
    suffix = ".exe" if sys.platform == "win32" else ""
    return ROOT / "target" / "release" / f"fluid_em_waves_widget{suffix}"


def capture_command(exe: Path, preset: str, steps: int, output: Path) -> list[str]:
    return [
        str(exe),
        "--preset",
        preset,
        "--frames",
        str(steps),
        "--theme",
        "dark",
        "--screenshot",
        str(output),
    ]


def encode_command(ffmpeg: str, frames: Path, output: Path, clip: DemoClip) -> list[str]:
    pattern = frames / "frame_%03d.png"
    filters = (
        f"scale=360:360:flags=lanczos,split[s0][s1];"
        f"[s0]palettegen=max_colors={clip.palette_colors}:stats_mode=diff[p];"
        f"[s1][p]{clip.palette_filter}"
    )
    return [
        ffmpeg,
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-framerate",
        str(FPS),
        "-i",
        str(pattern),
        "-frames:v",
        str(len(clip.steps)),
        "-vf",
        filters,
        "-gifflags",
        "+transdiff",
        "-loop",
        "0",
        str(output),
    ]


def capture_clip(exe: Path, ffmpeg: str, output_dir: Path, clip: DemoClip) -> None:
    target_dir = ROOT / "target"
    target_dir.mkdir(parents=True, exist_ok=True)
    output_dir.mkdir(parents=True, exist_ok=True)
    destination = output_dir / clip.filename
    with tempfile.TemporaryDirectory(prefix=f"{clip.preset}_", dir=target_dir) as tmp:
        frames = Path(tmp)
        for index, steps in enumerate(clip.steps):
            frame = frames / f"frame_{index:03d}.png"
            subprocess.run(capture_command(exe, clip.preset, steps, frame), check=True)
            if not frame.is_file():
                raise RuntimeError(f"capture did not write frame at step {steps}: {frame}")

        temporary_gif = output_dir / f".{destination.stem}.tmp.gif"
        try:
            subprocess.run(encode_command(ffmpeg, frames, temporary_gif, clip), check=True)
            if not temporary_gif.is_file():
                raise RuntimeError(f"FFmpeg did not write {temporary_gif}")
            size = temporary_gif.stat().st_size
            if size >= MAX_GIF_BYTES:
                raise RuntimeError(f"{clip.filename} is {size} bytes, target is below 2 MiB")
            temporary_gif.replace(destination)
        finally:
            temporary_gif.unlink(missing_ok=True)


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Capture and encode README demo GIFs.")
    parser.add_argument("--exe", type=Path, default=default_exe_path())
    parser.add_argument("--out-dir", type=Path, default=ROOT / "docs" / "media")
    parser.add_argument("--ffmpeg", default="ffmpeg", help="FFmpeg command or executable path")
    parser.add_argument(
        "--clip",
        choices=["all", *(clip.preset for clip in CLIPS)],
        default="all",
        help="Capture one demo clip or all clips.",
    )
    parser.add_argument(
        "--dry-run", action="store_true", help="List capture windows and encode commands"
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    ffmpeg = shutil.which(args.ffmpeg) if not Path(args.ffmpeg).is_file() else args.ffmpeg
    if not ffmpeg:
        print(f"error: FFmpeg executable not found: {args.ffmpeg}", file=sys.stderr)
        return 1
    if not args.dry_run and not args.exe.is_file():
        print(f"error: executable not found: {args.exe}", file=sys.stderr)
        return 1
    if args.dry_run:
        clips = (
            CLIPS
            if args.clip == "all"
            else tuple(clip for clip in CLIPS if clip.preset == args.clip)
        )
        for clip in clips:
            print(
                f"{clip.preset}: {len(clip.steps)} frames, steps "
                f"{clip.start}..{clip.steps[-1]} stride {clip.stride}, output {clip.filename}"
            )
            command = encode_command(ffmpeg, Path("<frames>"), args.out_dir / clip.filename, clip)
            print(" ".join(command))
        return 0

    try:
        clips = (
            CLIPS
            if args.clip == "all"
            else tuple(clip for clip in CLIPS if clip.preset == args.clip)
        )
        for clip in clips:
            capture_clip(args.exe, ffmpeg, args.out_dir, clip)
            print(f"wrote {args.out_dir / clip.filename}")
    except (OSError, subprocess.CalledProcessError, RuntimeError) as exc:
        print(f"error: GIF capture failed: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
