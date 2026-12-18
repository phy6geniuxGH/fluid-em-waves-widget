"""Python side of fluid_em_waves_widget: bindings to the Rust core plus reference tools."""

from fewpy._core import APP_VERSION, test_pattern

__all__ = ["APP_VERSION", "core_path", "test_pattern"]


def core_path() -> str:
    """Return the file path of the loaded Rust extension (worktree vs main checkout differ)."""
    from fewpy import _core

    return _core.__file__ or "<unknown>"
