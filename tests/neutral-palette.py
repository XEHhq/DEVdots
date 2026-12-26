"""Check neutral wallpaper routing through the same generator used at install."""
import importlib.util
from pathlib import Path
from unittest.mock import patch

path = Path(__file__).resolve().parents[1] / "scripts/generate-palette.py"
spec = importlib.util.spec_from_file_location("generate_palette", path)
palette = importlib.util.module_from_spec(spec)
spec.loader.exec_module(palette)

assert palette.neutral_pixels(bytes([0, 0, 0, 255, 255, 255]) * 2048)
assert palette.neutral_pixels(bytes([190, 184, 180]) * 4096)
assert not palette.neutral_pixels(bytes([15, 45, 190]) * 4096)
assert not palette.neutral_pixels(b"")
with patch.object(palette.subprocess, "run", side_effect=FileNotFoundError):
    assert not palette.is_neutral("sample.png")
