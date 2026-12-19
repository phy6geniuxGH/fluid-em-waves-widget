"""Tests for deterministic README GIF frame and FFmpeg command generation."""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

SCRIPT_PATH = Path(__file__).resolve().parents[2] / "scripts" / "capture_gifs.py"


def _load_capture_gifs_module():
    spec = importlib.util.spec_from_file_location("few_capture_gifs", SCRIPT_PATH)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def test_demo_frame_windows_match_shotlist():
    capture = _load_capture_gifs_module()
    fluid, em = capture.CLIPS
    assert len(fluid.steps) == 80
    assert len(em.steps) == 64
    assert (fluid.steps[0], fluid.steps[-1], fluid.stride) == (350, 666, 4)
    assert (em.steps[0], em.steps[-1], em.stride) == (550, 865, 5)


def test_capture_and_encode_commands_preserve_frame_settings(tmp_path: Path):
    capture = _load_capture_gifs_module()
    em = capture.CLIPS[1]
    screenshot = tmp_path / "frame_000.png"
    command = capture.capture_command(Path("widget.exe"), em.preset, 550, screenshot)
    assert command[command.index("--preset") + 1] == "double_slit"
    assert command[command.index("--frames") + 1] == "550"
    assert command[command.index("--screenshot") + 1] == str(screenshot)

    encode = capture.encode_command("ffmpeg", tmp_path, tmp_path / em.filename, em)
    assert encode[encode.index("-framerate") + 1] == "20"
    assert encode[encode.index("-frames:v") + 1] == "64"
    assert "palettegen=max_colors=24:stats_mode=diff" in encode[encode.index("-vf") + 1]
    assert encode[-1] == str(tmp_path / em.filename)
