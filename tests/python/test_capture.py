"""Tests for the stdlib-only preset screenshot capture script (`scripts/capture.py`)."""

from __future__ import annotations

import importlib.util
import struct
import sys
import zlib
from pathlib import Path

import pytest

SCRIPT_PATH = Path(__file__).resolve().parents[2] / "scripts" / "capture.py"
PNG_SIG = b"\x89PNG\r\n\x1a\n"


def _load_capture_module():
    spec = importlib.util.spec_from_file_location("few_capture", SCRIPT_PATH)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = mod
    spec.loader.exec_module(mod)
    return mod


def test_capture_lists_all_nine_presets_in_both_variants(capsys: pytest.CaptureFixture[str]):
    capture = _load_capture_module()
    assert len(capture.PRESETS) == 9
    assert capture.PRESETS[-1].preset_id == "phased_array"
    assert capture.PRESETS[-1].default_frames == 900
    fluid = [p.preset_id for p in capture.PRESETS if p.mode == "fluid"]
    em = [p.preset_id for p in capture.PRESETS if p.mode == "em"]
    assert fluid == ["von_karman", "jet", "two_vortices", "lid_cavity"]
    assert em == [
        "double_slit",
        "convex_lens",
        "waveguide_bend",
        "corner_reflector",
        "phased_array",
    ]

    rc = capture.main(["--dry-run", "--out-dir", "docs/media"])
    assert rc == 0
    lines = capsys.readouterr().out.strip().splitlines()
    assert len(lines) == 18
    for i, spec in enumerate(capture.PRESETS):
        dark, light = lines[2 * i], lines[2 * i + 1]
        for line in (dark, light):
            assert f"--preset {spec.preset_id}" in line
            assert f"--frames {spec.default_frames}" in line
        assert "--theme dark" in dark and "--expanded" not in dark
        assert dark.endswith(f"{spec.preset_id}.png")
        assert "--theme light --expanded" in light
        assert light.endswith(f"{spec.preset_id}_light.png")


def test_single_variant_and_frame_override(capsys: pytest.CaptureFixture[str]):
    capture = _load_capture_module()
    rc = capture.main(["--dry-run", "--variant", "light", "--preset", "jet", "--frames", "7"])
    assert rc == 0
    lines = capsys.readouterr().out.strip().splitlines()
    assert len(lines) == 1
    assert "--frames 7 --theme light --expanded --screenshot" in lines[0]
    assert lines[0].endswith("jet_light.png")


def test_capture_rejects_unknown_preset_and_nonpositive_frames():
    capture = _load_capture_module()
    assert capture.main(["--dry-run", "--preset", "unknown"]) == 2
    assert capture.main(["--dry-run", "--frames", "0"]) == 2


def test_select_presets_deduplicates_and_preserves_canonical_order():
    capture = _load_capture_module()
    picked = capture.select_presets(["phased_array", "jet", "phased_array", "von_karman"])
    assert [p.preset_id for p in picked] == ["von_karman", "jet", "phased_array"]


def test_capture_fails_when_process_exits_zero_without_writing_png(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
):
    capture = _load_capture_module()
    fake_exe = tmp_path / "fake_app.exe"
    fake_exe.write_bytes(b"stub")
    out_dir = tmp_path / "media"
    out_dir.mkdir()
    stale = out_dir / "jet.png"
    stale.write_bytes(capture.PNG_SIGNATURE + b"stale")

    # Simulate an executable that ignores --screenshot and exits 0 without writing anything.
    monkeypatch.setattr(capture.subprocess, "run", lambda cmd, check: None)
    rc = capture.main(["--exe", str(fake_exe), "--out-dir", str(out_dir), "--preset", "jet"])
    assert rc == 1
    assert stale.read_bytes() == capture.PNG_SIGNATURE + b"stale"
    assert list(out_dir.glob("*.tmp.png")) == []


def test_capture_replaces_destination_only_on_valid_png(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
):
    capture = _load_capture_module()
    fake_exe = tmp_path / "fake_app.exe"
    fake_exe.write_bytes(b"stub")
    out_dir = tmp_path / "media"
    out_dir.mkdir()
    dest = out_dir / "jet.png"
    dest.write_bytes(capture.PNG_SIGNATURE + b"old")

    image = _png(2, 2, bytes(range(16)))

    def fake_run(cmd: list[str], check: bool) -> None:
        assert check
        out_idx = cmd.index("--screenshot") + 1
        Path(cmd[out_idx]).write_bytes(image)

    monkeypatch.setattr(capture.subprocess, "run", fake_run)
    rc = capture.main(["--exe", str(fake_exe), "--out-dir", str(out_dir), "--preset", "jet"])
    assert rc == 0
    assert dest.read_bytes() == image
    assert (out_dir / "jet_light.png").read_bytes() == image
    assert list(out_dir.glob("*.tmp.png")) == []


def _png(w: int, h: int, rgba: bytes) -> bytes:
    """Encode RGBA8 the way the app does: filter byte 0 per row, one IDAT chunk."""

    def chunk(kind: bytes, body: bytes) -> bytes:
        crc = zlib.crc32(kind + body)
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", crc)

    rows = b"".join(b"\x00" + rgba[r * w * 4 : (r + 1) * w * 4] for r in range(h))
    ihdr = struct.pack(">II", w, h) + bytes([8, 6, 0, 0, 0])
    return (
        PNG_SIG + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")
    )


def test_read_png_round_trip_and_flat_image_is_rejected(tmp_path: Path):
    capture = _load_capture_module()
    good, flat = tmp_path / "good.png", tmp_path / "flat.png"
    good.write_bytes(_png(2, 1, bytes([1, 2, 3, 255, 4, 5, 6, 255])))
    flat.write_bytes(_png(2, 2, bytes([9, 9, 9, 255]) * 4))
    assert capture.read_png_rgba(good) == (2, 1, bytes([1, 2, 3, 255, 4, 5, 6, 255]))
    assert capture._is_valid_png(good)
    assert not capture._is_valid_png(flat)


def test_smoke_fails_when_image_does_not_change(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    capture = _load_capture_module()
    fake_exe = tmp_path / "fake_app.exe"
    fake_exe.write_bytes(b"stub")
    out_dir = tmp_path / "smoke"
    frames_seen: list[str] = []

    def run(evolving: bool):
        def fake_run(cmd: list[str], check: bool) -> None:
            frames = cmd[cmd.index("--frames") + 1]
            frames_seen.append(frames)
            first = 7 if evolving and frames != "1" else 1
            Path(cmd[cmd.index("--screenshot") + 1]).write_bytes(
                _png(2, 1, bytes([first] + [2] * 7))
            )

        monkeypatch.setattr(capture.subprocess, "run", fake_run)
        argv = ["--exe", str(fake_exe), "--out-dir", str(out_dir), "--preset", "jet"]
        return capture.main([*argv, "--variant", "dark", "--frames", "30", "--smoke"])

    assert run(evolving=False) == 1
    assert frames_seen == ["1", "30"]
    assert run(evolving=True) == 0
    assert (out_dir / "jet_step1.png").is_file() and (out_dir / "jet.png").is_file()
