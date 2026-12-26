"""Check neutral wallpaper routing through the same generator used at install."""
import importlib.util
import json
import tempfile
from pathlib import Path
from unittest.mock import patch

path = Path(__file__).resolve().parents[1] / "scripts/generate-palette.py"
spec = importlib.util.spec_from_file_location("generate_palette", path)
palette = importlib.util.module_from_spec(spec)
spec.loader.exec_module(palette)

assert palette.neutral_pixels(bytes([0, 0, 0, 255, 255, 255]) * 2048)
assert palette.neutral_pixels(bytes([190, 184, 180]) * 4096)
assert not palette.neutral_pixels(bytes([15, 45, 190]) * 4096)
assert not palette.neutral_pixels(bytes([3, 8, 26]) * 4096)
assert palette.neutral_pixels(bytes([255, 255, 255]) * 4056 + bytes([255, 0, 0]) * 40)
assert not palette.neutral_pixels(bytes([255, 255, 255]) * 4055 + bytes([255, 0, 0]) * 41)
assert not palette.neutral_pixels(b"")
with patch.object(palette.subprocess, "run", side_effect=FileNotFoundError):
    assert not palette.is_neutral("sample.png")

with tempfile.TemporaryDirectory() as directory:
    root = Path(directory)
    config = root / "matugen.toml"
    output = root / "chromium-theme.json"
    # A neutral wallpaper must publish charcoal even if the generator supplied blue.
    output.write_text('{"BrowserThemeColor":"#87ceeb"}')
    config.write_text(
        f'[templates.chromium_theme]\noutput_path = "{output}"\n'
    )
    palette.write_neutral_browser_color(config)
    assert json.loads(output.read_text()) == {"BrowserThemeColor": "#282828"}
